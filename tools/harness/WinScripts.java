import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.time.Duration;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Runs this build's Windows scripts on a real Windows machine, as the app runs them, and reads what they did
 * (harness PLAN item 3, IMPROVEMENTS #36; docs/harness/CONFIGS.md has the harness's other half).
 *
 *     javac -d out tools/harness/WinScripts.java
 *     javaw -cp out WinScripts <scripts dir> <work dir> <results.md>
 *
 * The scripts come from WindowsScriptsExportTest (app/core's jvmTest, `build/windows-scripts/`). Each is started the way
 * the app hands off (`Unattended.windowsBegins`, output discarded, input a pipe, from a process with no
 * console: javaw), so a wait that needs a console fails here as it failed on kai's PC (1.2.19, `timeout`). Stand-ins:
 * a short-lived process for the old build's pid, a .cmd for the new build that writes alive.json (or stays silent), a
 * msiexec.cmd ahead of the real one on PATH that notes each call and whether the keeper was held at that moment, and
 * the real msiexec with a file that is no MSI for the installer's error path. Those that name a person's folder run again
 * in one with an accent and the shell's own letters and in one in Japanese (B730). Every scenario runs at once, in its own
 * folder; the longest is the alive window (Unattended.ALIVE_SECONDS). Exit 1 when a scenario fails.
 */
public class WinScripts {
    static Path scripts, work;
    static Properties props = new Properties();
    static String hold, version, from;
    static int aliveSeconds, waitCeiling;
    static long pidToken;
    static Map<String, String> words = new java.util.HashMap<>();
    /** The stand-in program, compiled once (StandIn.cs): each scene runs a copy under an image name of its own. */
    static Path standInExe;
    static final List<String> images = java.util.Collections.synchronizedList(new ArrayList<>());

    record Result(String name, boolean ok, boolean skipped, List<String> seen) {}

    /** Folders as people's names make them: an accent and what the shell reads as its own, and letters no Western code page has. */
    static final Map<String, String> PEOPLE = Map.of(
        "accent", "Zo\u00eb M\u00fcller & S\u00f8n (100%)", "japanese", "\u65e5\u672c \u592a\u90ce");
    /** Which of them the scenario on this thread stands in; none for the work folder itself. */
    static final ThreadLocal<String> person = new ThreadLocal<>();

    /** One scenario's folder, files and observations. */
    static class Scene {
        final String name;
        /** This scene's program name, the scripts' image: one a scene, so a script's `taskkill /IM` ends nothing of another's. */
        final String image;
        final Path dir, bin;
        final List<String> seen = new ArrayList<>();
        final List<String> wrong = new ArrayList<>();
        final AtomicBoolean heldSeen = new AtomicBoolean(false);
        volatile boolean watching = true;
        Instant pidEnded;

        Scene(String name) throws IOException {
            String who = person.get();
            this.name = who == null ? name : name + ", " + who;
            // Long in a person's folder, as one they renamed: `tasklist` cuts a name at 25 letters, and the scripts' wait once looked
            // for the whole of it there (run 51831600002).
            synchronized (images) {
                image = "neue-scene-" + images.size() + (who == null ? "" : " as somebody renamed it");
                images.add(image);
            }
            dir = (who == null ? work : work.resolve(PEOPLE.get(who))).resolve(name);
            bin = dir.resolve("bin");
            Files.createDirectories(bin);
            Files.copy(standInExe, dir.resolve(image + ".exe"));
            Files.writeString(at("version"), version);
        }

        Path at(String f) { return dir.resolve(f); }

        String read(String f) throws IOException { return Files.exists(at(f)) ? Files.readString(at(f), StandardCharsets.ISO_8859_1) : ""; }

        String readUtf8(String f) throws IOException { return Files.readString(at(f), StandardCharsets.UTF_8); }

        void expect(boolean ok, String what) { (ok ? seen : wrong).add(what); }

        /** The script as this build wrote it, with this scene's folder and the pid to wait for. */
        String script(String file, long pid) throws IOException {
            // Read and written in what the app writes each in (Unattended.cmdFile, vbsFile): a mark, and UTF-16, for the script host.
            var in = file.endsWith(".vbs") ? StandardCharsets.UTF_16LE : StandardCharsets.UTF_8;
            String s = Files.readString(scripts.resolve(file), in)
                // A percent sign is written twice for the shell (Unattended.cmdValue).
                .replace("@DIR@", file.endsWith(".cmd") ? dir.toString().replace("%", "%%") : dir.toString())
                .replace("@IMAGE@", image)
                .replace(Long.toString(pidToken), Long.toString(pid));
            Files.writeString(at(file), s, in);
            return at(file).toString();
        }

        /**
         * The new build is this scene's program started plainly: it notes its start and its pid, and the quit file it found,
         * deletes that file as the app does (unless [keepsQuit]), then says it is alive ("alive"), never says so and stays
         * running as a hung build would ("hangs"), or just ends ("silent").
         */
        void standIn(String mode) throws IOException { standIn(mode, false); }

        void standIn(String mode, boolean keepsQuit) throws IOException {
            Files.writeString(at("mode"), mode);
            if (keepsQuit) Files.writeString(at("keeps-quit"), "");
        }

        /** The pids the new build's starts noted, in order. */
        List<Long> starts() throws IOException {
            return read("starts.log").lines().filter(l -> l.startsWith("started ")).map(l -> Long.parseLong(l.substring(8).trim())).toList();
        }

        /**
         * The starts once there are [times] of them, waited for a minute at most: a start is the script's last act, and on a machine at
         * its limit the program comes up seconds after the script has ended. One that never comes is still not there after the minute.
         */
        List<Long> starts(int times) throws Exception {
            Instant end = Instant.now().plusSeconds(60);
            while (starts().size() < times && Instant.now().isBefore(end)) Thread.sleep(200);
            return starts();
        }

        /** A msiexec ahead of the real one: notes its verb, its package and whether the keeper is held, and succeeds. */
        void stubMsiexec() throws IOException {
            // Its own folder by `%~dp0`: a path written in it would be read by whichever code page the script has set.
            String q = "%~dp0..\\quit";
            Files.writeString(bin.resolve("msiexec.cmd"), String.join("\r\n",
                "@echo off",
                "set \"H=none\"",
                "if exist \"" + q + "\" set /p H=<\"" + q + "\"",
                ">>\"%~dp0..\\msiexec.log\" echo %1 %~nx2 hold=%H%",
                "exit 0") + "\r\n", StandardCharsets.ISO_8859_1);
        }

        void cmd(String file, String... lines) throws IOException {
            Files.writeString(at(file), "@echo off\r\n" + String.join("\r\n", lines) + "\r\n", StandardCharsets.ISO_8859_1);
        }

        /** The old build: this scene's program, so its image is the scripts', ending after [seconds] (or never, for the ceiling). */
        Process oldBuild(int seconds) throws IOException {
            Process p = new ProcessBuilder(at(image + ".exe").toString(), "--old", Integer.toString(seconds))
                .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            p.onExit().thenRun(() -> pidEnded = Instant.now());
            return p;
        }

        /** Runs [script] as the app hands off to it, watching the quit file meanwhile; its time, or null when it did not end. */
        Duration run(String script, int timeoutSeconds, boolean stub) throws Exception {
            // As Unattended.windowsBegins: by its name, in its own folder.
            ProcessBuilder pb = new ProcessBuilder("cmd", "/d", "/c", ".\\" + Path.of(script).getFileName()).directory(dir.toFile())
                .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD);
            if (stub) pb.environment().put("PATH", bin + ";" + System.getenv("PATH"));
            Instant started = Instant.now();
            Process p = pb.start();
            Thread watch = new Thread(() -> {
                while (watching) {
                    try {
                        if (hold != null && read("quit").trim().equals(hold)) heldSeen.set(true);
                        Thread.sleep(100);
                    } catch (Exception ignored) { }
                }
            });
            watch.setDaemon(true);
            watch.start();
            boolean ended = p.waitFor(timeoutSeconds, TimeUnit.SECONDS);
            watching = false;
            if (!ended) {
                new ProcessBuilder("taskkill", "/T", "/F", "/PID", Long.toString(p.pid())).start().waitFor(20, TimeUnit.SECONDS);
                return null;
            }
            Thread.sleep(3000); // the stand-in a `start` launched writes its line
            return Duration.between(started, Instant.now());
        }

        FileTime created(String f) throws IOException {
            return (FileTime) Files.getAttribute(at(f), "creationTime");
        }

        void heldAndLetGo() throws IOException {
            if (hold == null) {
                seen.add("this build's script has no hold (before checkpoint 2): not checked");
                return;
            }
            expect(heldSeen.get(), "the quit file held '" + hold + "' while the script ran");
            expect(!Files.exists(at("quit")), "the hold let go at the end");
        }

        void waitedForOld(String marker) throws IOException {
            if (!Files.exists(at(marker))) { wrong.add(marker + " never written"); return; }
            Instant made = created(marker).toInstant();
            expect(pidEnded != null && !made.isBefore(pidEnded.minusMillis(500)),
                marker + " came after the old build ended (" + (pidEnded == null ? "it never ended" : Duration.between(pidEnded, made).toMillis() + " ms after") + ")");
        }

        boolean skipped;

        /** This build's scripts cannot be held to the scenario (before checkpoint 2): said, never passed. */
        Result skip(String why) { skipped = true; seen.add(why); return result(); }

        Result result() { return new Result(name, wrong.isEmpty(), skipped, concat(wrong.stream().map(w -> "WRONG: " + w).toList(), seen)); }
    }

    static List<String> concat(List<String> a, List<String> b) { List<String> l = new ArrayList<>(a); l.addAll(b); return l; }

    static String w(String key) { return words.getOrDefault(key, key.toLowerCase().replace('_', ' ')); }

    static boolean has(String script) { return props.getProperty("scripts", "").contains(script); }

    /**
     * The stand-in, one program for both builds, so the old build's image is the one the scripts wait on and end by name
     * (Unattended's wait by pid and image together, the review of G2). With `--old N` it is the old build and lives N
     * seconds; started plainly it is the new build (Scene.standIn).
     */
    static final String STAND_IN = """
        using System;
        using System.Diagnostics;
        using System.IO;
        using System.Threading;

        class StandIn {
            static int Main(string[] a) {
                if (a.Length == 2 && a[0] == "--old") { Thread.Sleep(int.Parse(a[1]) * 1000); return 0; }
                string dir = AppDomain.CurrentDomain.BaseDirectory;
                string log = Path.Combine(dir, "starts.log");
                File.AppendAllText(log, "started " + Process.GetCurrentProcess().Id + "\\r\\n");
                string quit = Path.Combine(dir, "quit");
                if (File.Exists(quit)) {
                    File.AppendAllText(log, "quit " + File.ReadAllText(quit).Trim() + "\\r\\n");
                    if (!File.Exists(Path.Combine(dir, "keeps-quit"))) File.Delete(quit);
                }
                string mode = File.Exists(Path.Combine(dir, "mode")) ? File.ReadAllText(Path.Combine(dir, "mode")).Trim() : "alive";
                if (mode == "alive") {
                    string version = File.ReadAllText(Path.Combine(dir, "version")).Trim();
                    File.WriteAllText(Path.Combine(dir, "alive.json"), "{\\\"version\\\":\\\"" + version + "\\\",\\\"serverAt\\\":1}");
                }
                if (mode == "hangs") Thread.Sleep(600000);
                return 0;
            }
        }
        """;

    /** Compiles the stand-in with the .NET Framework's own compiler, which every Windows runner carries. */
    static Path compileStandIn() throws Exception {
        Path src = work.resolve("StandIn.cs"), exe = work.resolve("StandIn.exe");
        Files.writeString(src, STAND_IN);
        String windir = System.getenv().getOrDefault("WINDIR", "C:\\Windows");
        for (String fw : List.of("Framework64", "Framework")) {
            Path csc = Path.of(windir, "Microsoft.NET", fw, "v4.0.30319", "csc.exe");
            if (!Files.exists(csc)) continue;
            Process p = new ProcessBuilder(csc.toString(), "/nologo", "/out:" + exe, src.toString()).redirectErrorStream(true).start();
            String said = new String(p.getInputStream().readAllBytes());
            if (p.waitFor(120, TimeUnit.SECONDS) && p.exitValue() == 0 && Files.exists(exe)) return exe;
            throw new IllegalStateException("csc could not compile the stand-in: " + said);
        }
        throw new IllegalStateException("no csc.exe under " + windir + "\\Microsoft.NET");
    }

    // ---- the scenarios ----

    static Result updateAlive() throws Exception {
        Scene s = new Scene("update-alive");
        s.standIn("alive");
        s.stubMsiexec();
        Files.writeString(s.at("new.msi"), "stand-in");
        Process old = s.oldBuild(5);
        Duration took = s.run(s.script("update.cmd", old.pid()), 120, true);
        s.expect(took != null, "the script ended" + (took == null ? "" : " in " + took.toSeconds() + " s"));
        String log = s.read("update.log");
        s.expect(log.contains(w("INSTALLING") + " " + version), "update.log says " + w("INSTALLING") + " " + version);
        s.expect(log.contains(w("ALIVE") + " " + version), "update.log says " + w("ALIVE") + " " + version);
        s.expect(!log.contains(w("ROLLED_BACK")), "nothing rolled back");
        s.expect(s.read("msiexec.log").lines().anyMatch(l -> l.startsWith("/i new.msi")), "msiexec /i new.msi ran (the stand-in on PATH)");
        s.waitedForOld("msiexec.log");
        s.expect(s.starts(1).size() == 1, "the new build started once");
        s.heldAndLetGo();
        return s.result();
    }

    static Result updateSilent(boolean kept) throws Exception {
        Scene s = new Scene(kept ? "update-silent" : "update-silent-nothing-kept");
        s.standIn("hangs");
        s.stubMsiexec();
        if (kept) Files.writeString(s.at("kept.msi"), "stand-in");
        Process old = s.oldBuild(3);
        Duration took = s.run(s.script("update.cmd", old.pid()), aliveSeconds + 120, true);
        s.expect(took != null && took.toSeconds() >= aliveSeconds * 9 / 10,
            "it waited the alive window (" + aliveSeconds + " s) before giving up: " + (took == null ? "never ended" : took.toSeconds() + " s"));
        String log = s.read("update.log");
        if (!kept) {
            // The new build is never taken out with nothing to put in its place.
            List<String> only = s.read("msiexec.log").lines().map(l -> l.split(" hold=")[0]).toList();
            s.expect(only.equals(List.of("/i new.msi")), "msiexec: the new build goes in and is left there: " + only);
            s.expect(log.contains(w("FAILED") + " " + version) && !log.contains(w("ROLLED_BACK")), "update.log says " + w("FAILED") + " " + version + ", and nothing of a way back");
            s.heldAndLetGo();
            return s.result();
        }
        s.expect(log.contains(w("ROLLED_BACK") + " " + version + " to " + from), "update.log says " + w("ROLLED_BACK") + " " + version + " to " + from);
        List<String> calls = s.read("msiexec.log").lines().map(l -> l.split(" hold=")[0]).toList();
        s.expect(calls.equals(List.of("/i new.msi", "/x new.msi", "/i kept.msi")), "msiexec: install, uninstall the new, install the kept: " + calls);
        List<Long> starts = s.starts(2);
        s.expect(starts.size() == 2, "started twice: the new build, then the kept one");
        s.expect(starts.size() == 2 && ProcessHandle.of(starts.get(0)).map(h -> !h.isAlive()).orElse(true),
            "the new build that never said it was alive was ended by the script");
        s.expect(starts.size() == 2 && ProcessHandle.of(starts.get(1)).map(ProcessHandle::isAlive).orElse(false),
            "the kept build it started runs");
        if (hold != null) {
            s.expect(s.read("msiexec.log").lines().filter(l -> l.startsWith("/x")).allMatch(l -> l.endsWith("hold=" + hold)),
                "held again before the kept build went back (the new build had let it go)");
        }
        s.heldAndLetGo();
        return s.result();
    }

    static Result updateInstallerFails() throws Exception {
        Scene s = new Scene("update-installer-fails");
        s.standIn("alive");
        Files.writeString(s.at("new.msi"), "this is not an installer");
        Process old = s.oldBuild(2);
        Duration took = s.run(s.script("update.cmd", old.pid()), 150, false);
        if (took == null) {
            new ProcessBuilder("taskkill", "/IM", "msiexec.exe", "/F").start().waitFor(20, TimeUnit.SECONDS);
            s.wrong.add("the script never ended: msiexec /passive waited on an error no one could answer, so an update with a broken download leaves no app");
            return s.result();
        }
        s.seen.add("the script ended in " + took.toSeconds() + " s");
        String log = s.read("update.log");
        s.expect(log.contains(w("FAILED") + " " + version), "update.log says " + w("FAILED") + " " + version + ": " + log.lines().filter(l -> l.contains(w("FAILED"))).findFirst().orElse("(no line)").trim());
        s.expect(!log.contains(w("ALIVE") + " " + version), "nothing claimed alive");
        s.expect(s.starts(1).size() == 1, "the old build started again, once");
        s.heldAndLetGo();
        return s.result();
    }

    static Result rollback() throws Exception {
        Scene s = new Scene("rollback");
        s.standIn("alive");
        s.stubMsiexec();
        Process old = s.oldBuild(4);
        Duration took = s.run(s.script("rollback.cmd", old.pid()), 90, true);
        s.expect(took != null, "the script ended");
        List<String> calls = s.read("msiexec.log").lines().map(l -> l.split(" hold=")[0]).toList();
        s.expect(calls.equals(List.of("/x new.msi", "/i kept.msi")), "msiexec: uninstall the new, install the kept: " + calls);
        s.waitedForOld("msiexec.log");
        s.expect(s.read("update.log").contains(w("ROLLED_BACK") + " " + version + " to " + from), "update.log says " + w("ROLLED_BACK"));
        s.expect(!s.starts(1).isEmpty(), "the kept build started");
        s.heldAndLetGo();
        return s.result();
    }

    static Result restart() throws Exception {
        Scene s = new Scene("restart");
        s.standIn("alive");
        Process old = s.oldBuild(5);
        Duration took = s.run(s.script("restart.cmd", old.pid()), 90, false);
        s.expect(took != null, "the script ended");
        s.starts(1);
        s.waitedForOld("starts.log");
        s.heldAndLetGo();
        return s.result();
    }

    static Result restartAfterPersonsQuit() throws Exception {
        Scene s = new Scene("restart-persons-quit");
        if (hold == null) return s.skip("no hold in this build: nothing to keep from it");
        s.standIn("alive", true); // a start that leaves the quit file, to see the script's own hands
        String quit = "1733600000000";
        Files.writeString(s.at("quit"), quit + "\r\n");
        Process old = s.oldBuild(3);
        Duration took = s.run(s.script("restart.cmd", old.pid()), 90, false);
        s.expect(took != null, "the script ended");
        s.expect(!s.heldSeen.get(), "the person's quit was never written over");
        s.expect(s.read("quit").trim().equals(quit), "the person's quit is still there at the end");
        return s.result();
    }

    /**
     * The rule the wait by image exists for: a pid the system gave again to another program is neither waited on nor
     * ended. Here a live `ping` holds the pid the restart is told to wait for.
     */
    static Result pidReused() throws Exception {
        Scene s = new Scene("pid-reused");
        if (!Files.readString(scripts.resolve("restart.cmd"), StandardCharsets.ISO_8859_1).contains("IMAGENAME")) {
            return s.skip("this build's scripts wait on the pid alone (before the review of G2)");
        }
        s.standIn("alive");
        Process other = new ProcessBuilder("ping", "-n", "150", "127.0.0.1")
            .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start();
        try {
            Duration took = s.run(s.script("restart.cmd", other.pid()), 90, false);
            s.expect(took != null && took.toSeconds() < 20, "it did not wait on another program under the pid: " + (took == null ? "never ended" : took.toSeconds() + " s"));
            s.expect(other.isAlive(), "the other program under the pid was not ended");
            s.expect(!s.starts(1).isEmpty(), "the app started");
            s.expect(!s.read("update.log").contains("ended it by force"), "update.log says nothing was ended by force");
            s.heldAndLetGo();
        } finally {
            other.destroyForcibly();
        }
        return s.result();
    }

    static Result ceiling() throws Exception {
        Scene s = new Scene("ceiling");
        if (waitCeiling == 0) return s.skip("no ceiling in this build's scripts (before checkpoint 2)");
        s.standIn("alive");
        Process old = s.oldBuild(100000);
        Duration took = s.run(s.script("restart.cmd", old.pid()), waitCeiling + 90, false);
        s.expect(took != null && took.toSeconds() >= waitCeiling * 9 / 10 && took.toSeconds() <= waitCeiling + 60,
            "it waited the ceiling (" + waitCeiling + " s), then went on: " + (took == null ? "never ended" : took.toSeconds() + " s"));
        s.expect(!old.isAlive(), "the old build that never ended was ended by force");
        if (old.isAlive()) old.destroyForcibly();
        s.expect(s.read("update.log").contains("ended it by force"), "update.log says it ended it by force");
        s.expect(!s.starts(1).isEmpty(), "the app started after");
        s.heldAndLetGo();
        return s.result();
    }

    static Result manual() throws Exception {
        Scene s = new Scene("manual");
        if (!has("manual.cmd")) return s.skip("this build has no manual-update script");
        s.standIn("alive");
        s.stubMsiexec();
        Process old = s.oldBuild(4);
        Duration took = s.run(s.script("manual.cmd", old.pid()), 90, true);
        s.expect(took != null, "the script ended");
        s.expect(s.read("msiexec.log").lines().anyMatch(l -> l.startsWith("/i new.msi")), "msiexec /i new.msi ran");
        s.waitedForOld("msiexec.log");
        s.expect(!s.starts(1).isEmpty(), "the new build started");
        s.heldAndLetGo();
        return s.result();
    }

    /**
     * Windows turns the program away, as it may where another program has its file open, and here one has, which shares it with nobody: for
     * eight seconds, and the script asks again, opens it once, and its log says so; for longer than it asks, and its log says that (B1646).
     */
    static Result turnedAway(boolean forGood) throws Exception {
        Scene s = new Scene(forGood ? "turned-away-for-good" : "turned-away");
        if (!Files.readString(scripts.resolve("manual.cmd"), StandardCharsets.ISO_8859_1).contains(":asks")) {
            return s.skip("this build's scripts ask once alone (the Kotlin app's)");
        }
        s.standIn("alive");
        s.stubMsiexec();
        // The other program is there first, however long it takes to begin, and reaches for the file once the old build runs from it, which
        // nobody can take while it does.
        String holds = "Set-Content -Path ($env:HELD + '.waits') -Value waits; "
            + "while (-not (Test-Path ($env:HELD + '.runs'))) { Start-Sleep -Milliseconds 20 }; $end = (Get-Date).AddSeconds(90); "
            + "while (-not $f -and (Get-Date) -lt $end) { try { $f = [IO.File]::Open($env:HELD, 'Open', 'ReadWrite', 'None') } catch { Start-Sleep -Milliseconds 20 } }; "
            + "if (-not $f) { exit 1 }; Set-Content -Path ($env:HELD + '.held') -Value held; "
            + "while (-not (Test-Path $env:RAN) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 20 }; Start-Sleep " + (forGood ? 120 : 8) + "; $f.Close()";
        ProcessBuilder pb = new ProcessBuilder("powershell", "-NoProfile", "-Command", holds)
            .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD);
        pb.environment().put("HELD", s.at(s.image + ".exe").toString());
        // Its eight seconds are counted from the installer's end, the step before the script asks, and not from when it took the file.
        pb.environment().put("RAN", s.at("msiexec.log").toString());
        Process holder = pb.start();
        try {
            Instant end = Instant.now().plusSeconds(240);
            while (!Files.exists(s.at(s.image + ".exe.waits")) && Instant.now().isBefore(end)) Thread.sleep(100);
            if (!Files.exists(s.at(s.image + ".exe.waits"))) {
                s.expect(false, "the other program began within 240 s, so that there was something to try");
                return s.result();
            }
            Process old = s.oldBuild(10);
            Files.writeString(s.at(s.image + ".exe.runs"), "runs");
            Duration took = s.run(s.script("manual.cmd", old.pid()), 150, true);
            s.expect(Files.exists(s.at(s.image + ".exe.held")), "the program's file was held by another");
            s.expect(took != null, "the script ended" + (took == null ? "" : " in " + took.toSeconds() + " s"));
            String said = s.read("update.log").trim();
            if (forGood) {
                s.expect(s.starts().isEmpty() && said.contains("Windows did not open it, asked 30 times"), "nothing was opened, and update.log says so: " + said);
            } else {
                s.expect(s.starts(1).size() == 1 && said.contains("Windows opened it when asked"), "the program was opened once, and update.log says how often it was asked: " + said);
            }
            s.heldAndLetGo();
        } finally {
            holder.destroyForcibly();
        }
        return s.result();
    }

    /** What the mend is for (B730): the same script without its `chcp`, as builds before it wrote theirs. Told, and held to nothing. */
    static Result unmended() throws Exception {
        Scene s = new Scene("manual-unmended");
        s.standIn("alive");
        s.stubMsiexec();
        Process old = s.oldBuild(2);
        String script = s.script("manual.cmd", old.pid());
        Files.writeString(s.at("manual.cmd"), s.readUtf8("manual.cmd").replace("chcp 65001 >nul\r\n", ""));
        Duration took = s.run(script, 90, true);
        s.seen.add("without chcp 65001 " + (took == null ? "the script never ended" : s.starts().isEmpty() ? "the app was not started again" : "the app was started all the same"));
        return s.result();
    }

    /**
     * A restart's script and an update's, both waiting for the same old build, as if the app had begun both. The scripts do not know of
     * one another: only the app keeps it to one (`OneHandOver`). Told, and held to nothing: why that is needed.
     */
    static Result bothAtOnce() throws Exception {
        Scene s = new Scene("restart-beside-update");
        s.standIn("alive");
        s.stubMsiexec();
        Process old = s.oldBuild(5);
        s.script("restart.cmd", old.pid());
        Process restart = new ProcessBuilder("cmd", "/d", "/c", ".\\restart.cmd").directory(s.dir.toFile())
            .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start();
        Duration took = s.run(s.script("update.cmd", old.pid()), aliveSeconds + 120, true);
        s.seen.add("the update " + (took == null ? "never ended" : "ended in " + took.toSeconds() + " s") + ", the restart " + (restart.isAlive() ? "never ended" : "ended"));
        s.seen.add("the app was started " + s.starts().size() + " times; the installer: " + s.read("msiexec.log").trim().replace("\r\n", ", "));
        s.seen.add("update.log: " + s.read("update.log").trim().replace("\r\n", ", "));
        return s.result();
    }

    /** Keep Neue running's check, as the scheduled task runs it (`wscript //B`), in each state of the quit file. */
    static Result keeper() throws Exception {
        Scene all = new Scene("keeper");
        record Case(String name, String quit, long ageMinutes, boolean starts) {}
        List<Case> cases = new ArrayList<>(List.of(new Case("no quit file", null, 0, true), new Case("the person quit", "1733600000000", 0, false)));
        if (hold != null) {
            int stale = Integer.parseInt(props.getProperty("holdMinutes", "30")) + 1;
            cases.add(new Case("a script's hold", hold, 0, false));
            cases.add(new Case("a hold " + stale + " minutes old (a script killed half-way)", hold, stale, true));
        }
        for (Case c : cases) {
            Scene s = new Scene("keeper-" + c.name.replaceAll("[^a-z0-9]+", "-"));
            s.standIn("alive");
            if (c.quit != null) {
                Files.writeString(s.at("quit"), c.quit + "\r\n");
                Files.setLastModifiedTime(s.at("quit"), FileTime.from(Instant.now().minus(Duration.ofMinutes(c.ageMinutes))));
            }
            String keeper = s.script("keeper.vbs", 0);
            Process p = new ProcessBuilder("wscript", "//B", keeper).redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD).start();
            boolean ended = p.waitFor(60, TimeUnit.SECONDS);
            Thread.sleep(4000); // for one that must not come
            boolean started = !s.starts(c.starts ? 1 : 0).isEmpty();
            all.expect(ended && started == c.starts, c.name + ": " + (c.starts ? "starts the app" : "starts nothing") + (ended ? "" : " (wscript never ended)") + (started != c.starts ? " — but it " + (started ? "started it" : "did not") : ""));
        }
        return all.result();
    }

    public static void main(String[] a) throws Exception {
        scripts = Path.of(a[0]);
        work = Path.of(a[1]);
        Path results = Path.of(a[2]);
        try (var in = Files.newInputStream(scripts.resolve("scripts.properties"))) { props.load(in); }
        hold = props.getProperty("hold");
        version = props.getProperty("version");
        from = props.getProperty("from");
        aliveSeconds = Integer.parseInt(props.getProperty("aliveSeconds"));
        waitCeiling = Integer.parseInt(props.getProperty("waitCeiling", "0"));
        pidToken = Long.parseLong(props.getProperty("pid"));
        for (String kv : props.getProperty("words", "").split(",")) {
            String[] p = kv.split(":", 2);
            if (p.length == 2 && !p[1].equals("null")) words.put(p[0], p[1]);
        }
        Files.createDirectories(work);
        standInExe = compileStandIn();
        record Named(String name, Callable<Result> run) {}
        List<Named> scenes = new ArrayList<>(List.of(
            new Named("update-alive", WinScripts::updateAlive), new Named("update-silent", () -> updateSilent(true)),
            new Named("update-installer-fails", WinScripts::updateInstallerFails), new Named("restart", WinScripts::restart),
            new Named("restart-persons-quit", WinScripts::restartAfterPersonsQuit), new Named("ceiling", WinScripts::ceiling),
            new Named("manual", WinScripts::manual), new Named("turned-away", () -> turnedAway(false)),
            new Named("turned-away-for-good", () -> turnedAway(true)), new Named("keeper", WinScripts::keeper), new Named("pid-reused", WinScripts::pidReused),
            new Named("restart-beside-update", WinScripts::bothAtOnce)));
        // Kotlin's script asks for no file there.
        if (Files.readString(scripts.resolve("update.cmd"), StandardCharsets.ISO_8859_1).contains("if not exist \"%KEPT%\""))
            scenes.add(new Named("update-silent-nothing-kept", () -> updateSilent(false)));
        if (has("rollback.cmd")) scenes.add(new Named("rollback", WinScripts::rollback));
        List<Named> plain = new ArrayList<>(scenes);
        plain.add(new Named("unmended", WinScripts::unmended));
        // Every script once more where a person's folder has other letters, the way back after a build that never answers among them.
        for (String who : new java.util.TreeSet<>(PEOPLE.keySet())) {
            for (Named n : plain) {
                if (!List.of("update-alive", "update-silent", "restart", "manual", "keeper", "rollback", "unmended").contains(n.name())) continue;
                scenes.add(new Named(n.name() + ", " + who, () -> {
                    person.set(who);
                    try { return n.run().call(); } finally { person.remove(); }
                }));
            }
        }
        ExecutorService pool = Executors.newFixedThreadPool(scenes.size());
        List<Future<Result>> futures = new ArrayList<>();
        for (Named n : scenes) futures.add(pool.submit(n.run()));
        List<Result> done = new ArrayList<>();
        for (int i = 0; i < futures.size(); i++) {
            try {
                done.add(futures.get(i).get(aliveSeconds + 240L, TimeUnit.SECONDS));
            } catch (Exception e) {
                done.add(new Result(scenes.get(i).name(), false, false, List.of("WRONG: the scenario failed to run: " + e)));
            }
        }
        pool.shutdownNow();
        // What the scenes left running (the kept build a hung update started): each scene's image is its own.
        for (String image : images) {
            new ProcessBuilder("taskkill", "/F", "/IM", image + ".exe").redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD).start().waitFor(20, TimeUnit.SECONDS);
        }
        StringBuilder md = new StringBuilder("### The Windows scripts, run on Windows\n\n");
        md.append("This build's scripts (alive window ").append(aliveSeconds).append(" s")
            .append(Files.readString(scripts.resolve("restart.cmd"), StandardCharsets.ISO_8859_1).contains("IMAGENAME") ? ", the old process by pid and image" : ", the old process by pid")
            .append(waitCeiling > 0 ? ", wait ceiling " + waitCeiling + " s" : ", no wait ceiling")
            .append(hold != null ? ", hold '" + hold + "'" : ", no hold").append("), each started as the app hands off, with no console.\n\n");
        md.append("| scenario | verdict | what was seen |\n|---|---|---|\n");
        boolean ok = true;
        for (Result r : done) {
            ok &= r.ok();
            md.append("| ").append(r.name()).append(" | ").append(!r.ok() ? "**wrong**" : r.skipped() ? "not in this build" : "as it should").append(" | ")
                .append(String.join("<br>", r.seen()).replace("|", "/")).append(" |\n");
        }
        Files.writeString(results, md.toString());
        System.out.println(md);
        System.exit(ok ? 0 : 1);
    }
}
