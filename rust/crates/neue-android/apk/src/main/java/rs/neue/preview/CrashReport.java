package rs.neue.preview;

import java.util.Arrays;
import java.util.List;

/**
 * What of a crash somebody may share ({@code docs/release/CRASHES.md}): the same report {@code neue-host/src/crash_report.rs}
 * makes, line for line, in Java since the crash screen may stand where the library cannot load. A report is made of what is
 * known to be the app's (the system's line, the kind of error, the functions it was in) and never of the trace with things
 * taken out, since an error's words can be a deck's name or what somebody typed. No Android here, so
 * {@code neue-host/tests/crash_report.rs} runs it beside Rust's on any JVM.
 */
final class CrashReport {
    private CrashReport() {}

    private static final List<String> SAID = Arrays.asList(
            "called `Option::unwrap()` on a `None` value",
            "index out of bounds: the len is N but the index is N",
            "range start index N out of range for slice of length N",
            "range end index N out of range for slice of length N",
            "slice index starts at N but ends at N",
            "attempt to add with overflow",
            "attempt to subtract with overflow",
            "attempt to multiply with overflow",
            "attempt to negate with overflow",
            "attempt to divide by zero",
            "attempt to divide with overflow",
            "attempt to calculate the remainder with a divisor of zero",
            "RefCell already borrowed",
            "RefCell already mutably borrowed",
            "already borrowed: BorrowMutError",
            "already mutably borrowed: BorrowError",
            "capacity overflow",
            "explicit panic");

    private static final String UNWRAPPED = "called `Result::unwrap()` on an `Err` value";
    private static final String NATIVE = "The app ended in native code";
    private static final String KEPT = "(its words stay on this device)";

    private static final String[] PACKAGES = {
        "com.kaiharimoto.", "rs.neue.", "java.", "javax.", "jdk.", "sun.", "kotlin.", "kotlinx.", "android.", "androidx.",
        "com.android."
    };

    private static final int FRAMES = 60;
    private static final int LINE = 240;

    /** The report of a kept crash. */
    static String of(String kept) {
        StringBuilder out = new StringBuilder();
        String trace = kept;
        int gap = kept.indexOf("\n\n");
        if (gap >= 0) {
            String head = kept.substring(0, gap);
            if (head.trim().startsWith("Neue") && head.indexOf('\n') < 0) {
                out.append(cut(head.trim())).append("\n\n");
                trace = kept.substring(gap + 2);
            }
        }
        int frames = 0;
        String[] lines = trace.split("\n", -1);
        for (int n = 0; n < lines.length; n++) {
            String line = lines[n].trim();
            String said;
            if (n == 0) {
                said = headline(line);
            } else if (line.startsWith("Caused by: ")) {
                said = "Caused by: " + headline(line.substring("Caused by: ".length()));
            } else {
                said = line.startsWith("at ") ? managed(line.substring(3)) : null;
                if (said == null) {
                    said = nativeLine(line);
                }
                if (said != null && ++frames > FRAMES) {
                    said = null;
                }
            }
            if (said != null) {
                out.append(cut(said)).append('\n');
            }
        }
        return out.toString();
    }

    private static String cut(String line) {
        return line.codePointCount(0, line.length()) <= LINE ? line : line.substring(0, line.offsetByCodePoints(0, LINE));
    }

    private static String headline(String line) {
        int colon = line.indexOf(": ");
        String kind = colon < 0 ? line : line.substring(0, colon);
        String words = colon < 0 ? "" : line.substring(colon + 2);
        if (kind.equals("panic")) {
            words = words.trim();
            if (SAID.contains(words.replaceAll("[0-9]+", "N"))) {
                return line;
            }
            return words.startsWith(UNWRAPPED) ? "panic: " + UNWRAPPED + " " + KEPT : "panic: " + KEPT;
        }
        if (only(kind, "_.$") && kind.indexOf('.') >= 0) {
            return words.isEmpty() ? kind : kind + ": " + KEPT;
        }
        return line.startsWith(NATIVE) ? NATIVE : "an error " + KEPT;
    }

    private static String managed(String frame) {
        String of = frame.startsWith("java.base/") ? frame.substring("java.base/".length()) : frame;
        for (String known : PACKAGES) {
            if (of.startsWith(known)) {
                return only(frame, "_.$<>:{}()-/ ") ? "  at " + frame : null;
            }
        }
        return null;
    }

    private static String nativeLine(String line) {
        String said;
        if (line.startsWith("signal: ")) {
            said = "  " + line;
        } else {
            int gap = line.indexOf("  ");
            if (!line.startsWith("#") || gap < 0) {
                return null;
            }
            String place = line.substring(gap + 2);
            int open = place.indexOf(" (");
            String library = open < 0 ? place : place.substring(0, open);
            library = library.substring(library.lastIndexOf('/') + 1);
            said = "  " + line.substring(0, gap) + " " + library + (open < 0 ? "" : place.substring(open));
        }
        return only(said, "_.$<>:()+#=- ") ? said : null;
    }

    /** Whether {@code words} is ASCII letters, digits and {@code others} alone. */
    private static boolean only(String words, String others) {
        for (int i = 0; i < words.length(); i++) {
            char c = words.charAt(i);
            boolean plain = c >= '0' && c <= '9' || c >= 'A' && c <= 'Z' || c >= 'a' && c <= 'z' || others.indexOf(c) >= 0;
            if (!plain) {
                return false;
            }
        }
        return !words.isEmpty();
    }
}
