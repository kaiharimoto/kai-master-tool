package rs.neue.preview;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

/** The APK's report of each crash in a folder, for {@code crash_report.rs} to hold to Rust's. */
public final class CrashReports {
    private CrashReports() {}

    public static void main(String[] args) throws Exception {
        for (int n = 0; n < Integer.parseInt(args[1]); n++) {
            Path kept = Paths.get(args[0], n + ".txt");
            String report = CrashReport.of(new String(Files.readAllBytes(kept), StandardCharsets.UTF_8));
            Files.write(Paths.get(args[0], n + ".out"), report.getBytes(StandardCharsets.UTF_8));
        }
    }
}
