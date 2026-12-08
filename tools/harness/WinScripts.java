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
 * the app hands off (`ProcessBuilder("cmd", "/c", script)`, output discarded, input a pipe, from a process with no
 * console: javaw), so a wait that needs a console fails here as it failed on kai's PC (1.2.19, `timeout`). Stand-ins:
 * a short-lived process for the old build's pid, a .cmd for the new build that writes alive.json (or stays silent), a
 * msiexec.cmd ahead of the real one on PATH that notes each call and whether the keeper was held at that moment, and
 * the real msiexec with a file that is no MSI for the installer's error path. Every scenario runs at once, in its own
 * folder; the longest is the alive window (Unattended.ALIVE_SECONDS). Exit 1 when a scenario fails.
 */
public class WinScripts {
    static Path scripts, work;
    static Properties props = new Properties();
    static String hold, version, from;
    static int aliveSeconds, waitCeiling;
    static long pidToken;
    static Map<String, String> words = new java.util.HashMap<>();

    record Result(String name, boolean ok, boolean skipped, List<String> seen) {}

    /** One scenario's folder, files and observations. */
    static class Scene {
        final String name;
        final Path dir, bin;
        final List<String> seen = new ArrayList<>();
        final List<String> wrong = new ArrayList<>();
        final AtomicBoolean heldSeen = new AtomicBoolean(false);
        volatile boolean watching = true;
        Instant pidEnded;

        Scene(String name) throws IOException {
            this.name = name;
            dir = work.resolve(name);
            bin = dir.resolve("bin");
            Files.createDirectories(bin);
        }

        Path at(String f) { return dir.resolve(f); }

        String read(String f) throws IOException { return Files.exists(at(f)) ? Files.readString(at(f), StandardCharsets.ISO_8859_1) : ""; }

        void expect(boolean ok, String what) { (ok ? seen : wrong).add(what); }

        /** The script as this build wrote it, with this scene's folder and the pid to wait for. */
        String script(String file, long pid) throws IOException {
            String s = Files.readString(scripts.resolve(file), StandardCharsets.ISO_8859_1)
                .replace("@DIR@", dir.toString())
                .replace(Long.toString(pidToken), Long.toString(pid));
            Files.writeString(at(file), s, StandardCharsets.ISO_8859_1);
            return at(file).toString();
        }

        /** The new build: notes its start and the quit file it found, deletes the quit file as the app does, and says it is alive (or not). */
        void standIn(boolean alive) throws IOException {
            String q = at("quit").toString();
            cmd("neue.cmd",
                ">>\"" + at("starts.log") + "\" echo started",
                "if exist \"" + q + "\" (>>\"" + at("starts.log") + "\" type \"" + q + "\")",
                "del /q \"" + q + "\" 2>nul",
                alive ? ">\"" + at("alive.json") + "\" echo {\"version\":\"" + version + "\",\"at\":1}" : "rem silent: never says it is alive",
                "exit");
        }

        /** A msiexec ahead of the real one: notes its verb, its package and whether the keeper is held, and succeeds. */
        void stubMsiexec() throws IOException {
            String q = at("quit").toString();
            Files.writeString(bin.resolve("msiexec.cmd"), String.join("\r\n",
                "@echo off",
                "set \"H=none\"",
                "if exist \"" + q + "\" set /p H=<\"" + q + "\"",
                ">>\"" + at("msiexec.log") + "\" echo %1 %~nx2 hold=%H%",
                "exit 0") + "\r\n", StandardCharsets.ISO_8859_1);
        }

        void cmd(String file, String... lines) throws IOException {
            Files.writeString(at(file), "@echo off\r\n" + String.join("\r\n", lines) + "\r\n", StandardCharsets.ISO_8859_1);
        }

        /** The old build: a process that ends after [seconds] (or never, for the ceiling). */
        Process oldBuild(int seconds) throws IOException {
            Process p = new ProcessBuilder("ping", "-n", Integer.toString(seconds + 1), "127.0.0.1")
                .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            p.onExit().thenRun(() -> pidEnded = Instant.now());
            return p;
        }

        /** Runs [script] as the app hands off to it, watching the quit file meanwhile; its time, or null when it did not end. */
        Duration run(String script, int timeoutSeconds, boolean stub) throws Exception {
            ProcessBuilder pb = new ProcessBuilder("cmd", "/c", script).directory(dir.toFile())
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

    // ---- the scenarios ----

    static Result updateAlive() throws Exception {
        Scene s = new Scene("update-alive");
        s.standIn(true);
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
        s.expect(s.read("starts.log").lines().filter(l -> l.equals("started")).count() == 1, "the new build started once");
        s.heldAndLetGo();
        return s.result();
    }

    static Result updateSilent() throws Exception {
        Scene s = new Scene("update-silent");
        s.standIn(false);
        s.stubMsiexec();
        Process old = s.oldBuild(3);
        Duration took = s.run(s.script("update.cmd", old.pid()), aliveSeconds + 120, true);
        s.expect(took != null && took.toSeconds() >= aliveSeconds * 9 / 10,
            "it waited the alive window (" + aliveSeconds + " s) before giving up: " + (took == null ? "never ended" : took.toSeconds() + " s"));
        String log = s.read("update.log");
        s.expect(log.contains(w("ROLLED_BACK") + " " + version + " to " + from), "update.log says " + w("ROLLED_BACK") + " " + version + " to " + from);
        List<String> calls = s.read("msiexec.log").lines().map(l -> l.split(" hold=")[0]).toList();
        s.expect(calls.equals(List.of("/i new.msi", "/x new.msi", "/i kept.msi")), "msiexec: install, uninstall the new, install the kept: " + calls);
        s.expect(s.read("starts.log").lines().filter(l -> l.equals("started")).count() == 2, "started twice: the new build, then the kept one");
        if (hold != null) {
            s.expect(s.read("msiexec.log").lines().filter(l -> l.startsWith("/x")).allMatch(l -> l.endsWith("hold=" + hold)),
                "held again before the kept build went back (the new build had let it go)");
        }
        s.heldAndLetGo();
        return s.result();
    }

    static Result updateInstallerFails() throws Exception {
        Scene s = new Scene("update-installer-fails");
        s.standIn(true);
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
        s.expect(s.read("starts.log").lines().filter(l -> l.equals("started")).count() == 1, "the old build started again, once");
        s.heldAndLetGo();
        return s.result();
    }

    static Result rollback() throws Exception {
        Scene s = new Scene("rollback");
        s.standIn(true);
        s.stubMsiexec();
        Process old = s.oldBuild(4);
        Duration took = s.run(s.script("rollback.cmd", old.pid()), 90, true);
        s.expect(took != null, "the script ended");
        List<String> calls = s.read("msiexec.log").lines().map(l -> l.split(" hold=")[0]).toList();
        s.expect(calls.equals(List.of("/x new.msi", "/i kept.msi")), "msiexec: uninstall the new, install the kept: " + calls);
        s.waitedForOld("msiexec.log");
        s.expect(s.read("update.log").contains(w("ROLLED_BACK") + " " + version + " to " + from), "update.log says " + w("ROLLED_BACK"));
        s.expect(s.read("starts.log").contains("started"), "the kept build started");
        s.heldAndLetGo();
        return s.result();
    }

    static Result restart() throws Exception {
        Scene s = new Scene("restart");
        s.standIn(true);
        Process old = s.oldBuild(5);
        Duration took = s.run(s.script("restart.cmd", old.pid()), 90, false);
        s.expect(took != null, "the script ended");
        s.waitedForOld("starts.log");
        s.heldAndLetGo();
        return s.result();
    }

    static Result restartAfterPersonsQuit() throws Exception {
        Scene s = new Scene("restart-persons-quit");
        if (hold == null) return s.skip("no hold in this build: nothing to keep from it");
        s.cmd("neue.cmd", ">>\"" + s.at("starts.log") + "\" echo started", "exit"); // a start that leaves the quit file, to see the script's own hands
        String quit = "1733600000000";
        Files.writeString(s.at("quit"), quit + "\r\n");
        Process old = s.oldBuild(3);
        Duration took = s.run(s.script("restart.cmd", old.pid()), 90, false);
        s.expect(took != null, "the script ended");
        s.expect(!s.heldSeen.get(), "the person's quit was never written over");
        s.expect(s.read("quit").trim().equals(quit), "the person's quit is still there at the end");
        return s.result();
    }

    static Result ceiling() throws Exception {
        Scene s = new Scene("ceiling");
        if (waitCeiling == 0) return s.skip("no ceiling in this build's scripts (before checkpoint 2)");
        s.standIn(true);
        Process old = s.oldBuild(100000);
        Duration took = s.run(s.script("restart.cmd", old.pid()), waitCeiling + 90, false);
        s.expect(took != null && took.toSeconds() >= waitCeiling * 9 / 10 && took.toSeconds() <= waitCeiling + 60,
            "it waited the ceiling (" + waitCeiling + " s), then went on: " + (took == null ? "never ended" : took.toSeconds() + " s"));
        s.expect(!old.isAlive(), "the old build that never ended was ended by force");
        if (old.isAlive()) old.destroyForcibly();
        s.expect(s.read("update.log").contains("ended it by force"), "update.log says it ended it by force");
        s.expect(s.read("starts.log").contains("started"), "the app started after");
        s.heldAndLetGo();
        return s.result();
    }

    static Result manual() throws Exception {
        Scene s = new Scene("manual");
        if (!has("manual.cmd")) return s.skip("this build has no manual-update script");
        s.standIn(true);
        s.stubMsiexec();
        Process old = s.oldBuild(4);
        Duration took = s.run(s.script("manual.cmd", old.pid()), 90, true);
        s.expect(took != null, "the script ended");
        s.expect(s.read("msiexec.log").lines().anyMatch(l -> l.startsWith("/i new.msi")), "msiexec /i new.msi ran");
        s.waitedForOld("msiexec.log");
        s.expect(s.read("starts.log").contains("started"), "the new build started");
        s.heldAndLetGo();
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
            Scene s = new Scene("keeper/" + c.name.replaceAll("[^a-z0-9]+", "-"));
            s.cmd("neue.cmd", ">>\"" + s.at("starts.log") + "\" echo started", "exit");
            if (c.quit != null) {
                Files.writeString(s.at("quit"), c.quit + "\r\n");
                Files.setLastModifiedTime(s.at("quit"), FileTime.from(Instant.now().minus(Duration.ofMinutes(c.ageMinutes))));
            }
            String keeper = s.script("keeper.vbs", 0);
            Process p = new ProcessBuilder("wscript", "//B", keeper).redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD).start();
            boolean ended = p.waitFor(60, TimeUnit.SECONDS);
            Thread.sleep(4000);
            boolean started = s.read("starts.log").contains("started");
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
        record Named(String name, Callable<Result> run) {}
        List<Named> scenes = new ArrayList<>(List.of(
            new Named("update-alive", WinScripts::updateAlive), new Named("update-silent", WinScripts::updateSilent),
            new Named("update-installer-fails", WinScripts::updateInstallerFails), new Named("restart", WinScripts::restart),
            new Named("restart-persons-quit", WinScripts::restartAfterPersonsQuit), new Named("ceiling", WinScripts::ceiling),
            new Named("manual", WinScripts::manual), new Named("keeper", WinScripts::keeper)));
        if (has("rollback.cmd")) scenes.add(new Named("rollback", WinScripts::rollback));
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
        StringBuilder md = new StringBuilder("### The Windows scripts, run on Windows\n\n");
        md.append("This build's scripts (alive window ").append(aliveSeconds).append(" s")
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
