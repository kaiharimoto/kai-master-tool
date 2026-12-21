package rs.neue.preview;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Android's own trace of a native crash, read (docs/rust/R5.md, R5.3): the tombstone {@code
 * ApplicationExitInfo.getTraceInputStream} hands over on Android 12 (API 31) and up, a protobuf ({@code
 * system/core/debuggerd/proto/tombstone.proto}). Only the few fields a report needs are decoded, by hand and with no
 * library: the signal, the abort message, and the frames of the thread that crashed. A field this does not know is passed
 * over, and a trace cut short gives what came before the cut. Nothing of Android's is used here, so
 * {@code checks/TombstoneCheck.java} holds it on any JVM.
 */
final class Tombstone {
    /** One frame of the crashed thread. */
    static final class Frame {
        long pc;
        String function = "";
        long offset;
        String file = "";
        String build = "";
    }

    /** The most frames a report keeps. */
    static final int FRAMES = 64;

    String signal = "";
    String code = "";
    long fault;
    boolean hasFault;
    String abort = "";
    /** The crashed thread's name and its frames, the innermost first. */
    String thread = "";
    final List<Frame> frames = new ArrayList<>();

    private long tid;

    /** The bytes' fields read as {@code fields} takes them: a number, or a run of bytes. */
    private interface Fields {
        void field(int number, long value, byte[] bytes);
    }

    /** What the trace says, or as much of it as reads. */
    static Tombstone read(byte[] bytes) {
        Tombstone out = new Tombstone();
        // The threads come after the thread's number, but a map's order is nobody's promise: the number is read first.
        each(bytes, (number, value, run) -> {
            if (number == 6) {
                out.tid = value;
            }
        });
        each(bytes, (number, value, run) -> {
            if (number == 10 && run != null) {
                out.signal(run);
            } else if (number == 14 && run != null) {
                out.abort = words(run);
            } else if (number == 16 && run != null) {
                out.thread(run);
            }
        });
        return out;
    }

    /** {@code Signal}: its name, its code's name and where the fault was. */
    private void signal(byte[] bytes) {
        each(bytes, (number, value, run) -> {
            if (number == 2 && run != null) {
                signal = words(run);
            } else if (number == 4 && run != null) {
                code = words(run);
            } else if (number == 8) {
                hasFault = value != 0;
            } else if (number == 9) {
                fault = value;
            }
        });
    }

    /** An entry of {@code map<uint32, Thread> threads}: kept when it is the thread that crashed. */
    private void thread(byte[] bytes) {
        long[] key = {0};
        byte[][] held = {null};
        each(bytes, (number, value, run) -> {
            if (number == 1) {
                key[0] = value;
            } else if (number == 2 && run != null) {
                held[0] = run;
            }
        });
        if (key[0] != tid || held[0] == null) {
            return;
        }
        each(held[0], (number, value, run) -> {
            if (number == 2 && run != null) {
                thread = words(run);
            } else if (number == 4 && run != null && frames.size() < FRAMES) {
                frames.add(frame(run));
            }
        });
    }

    /** {@code BacktraceFrame}. */
    private static Frame frame(byte[] bytes) {
        Frame frame = new Frame();
        each(bytes, (number, value, run) -> {
            if (number == 1) {
                frame.pc = value;
            } else if (number == 4 && run != null) {
                frame.function = words(run);
            } else if (number == 5) {
                frame.offset = value;
            } else if (number == 6 && run != null) {
                frame.file = words(run);
            } else if (number == 8 && run != null) {
                frame.build = words(run);
            }
        });
        return frame;
    }

    private static String words(byte[] bytes) {
        return new String(bytes, StandardCharsets.UTF_8);
    }

    /** Every field of a message, in its order, until the bytes end or stop reading as one. */
    private static void each(byte[] bytes, Fields fields) {
        int[] at = {0};
        while (at[0] < bytes.length) {
            long tag = number(bytes, at);
            int number = (int) (tag >>> 3);
            if (at[0] < 0 || number <= 0) {
                return;
            }
            switch ((int) (tag & 7)) {
                case 0: {
                    long value = number(bytes, at);
                    if (at[0] < 0) {
                        return;
                    }
                    fields.field(number, value, null);
                    break;
                }
                case 1:
                    at[0] += 8;
                    break;
                case 2: {
                    long length = number(bytes, at);
                    if (at[0] < 0 || length < 0 || length > bytes.length - at[0]) {
                        return;
                    }
                    byte[] run = new byte[(int) length];
                    System.arraycopy(bytes, at[0], run, 0, run.length);
                    at[0] += run.length;
                    fields.field(number, 0, run);
                    break;
                }
                case 5:
                    at[0] += 4;
                    break;
                default:
                    return;
            }
        }
    }

    /** A varint, {@code at} moved past it; {@code at} below nothing where the bytes end inside one. */
    private static long number(byte[] bytes, int[] at) {
        long value = 0;
        for (int shift = 0; shift < 64; shift += 7) {
            if (at[0] >= bytes.length) {
                break;
            }
            byte read = bytes[at[0]++];
            value |= (long) (read & 0x7f) << shift;
            if (read >= 0) {
                return value;
            }
        }
        at[0] = -1;
        return 0;
    }

    /** Whether nothing of a crash was read. */
    boolean empty() {
        return signal.isEmpty() && frames.isEmpty();
    }

    /** The signal in a line: {@code SIGSEGV (SEGV_MAPERR) at 0x0}. */
    String said() {
        String said = signal.isEmpty() ? "no signal" : signal;
        // An abort's code (SI_TKILL, SI_QUEUE) says only how it was sent.
        if (!code.isEmpty() && !code.startsWith("SI_")) {
            said += " (" + code + ")";
        }
        return hasFault ? said + String.format(Locale.ROOT, " at 0x%x", fault) : said;
    }

    /** A frame as a tombstone's text writes it: {@code #03 pc 0000000000012345  <file> (<function>+16) (BuildId: <id>)}. */
    private static String line(int n, Frame frame) {
        String out = String.format(Locale.ROOT, "#%02d pc %016x  %s", n, frame.pc, frame.file.isEmpty() ? "<unknown>" : frame.file);
        if (!frame.function.isEmpty()) {
            out += " (" + frame.function + "+" + frame.offset + ")";
        }
        return frame.build.isEmpty() ? out : out + " (BuildId: " + frame.build + ")";
    }

    /**
     * The crash as a report's lines, the first of them {@code signal: <signal>}, which with the first frame of the app's own
     * library is what the journal's fingerprint is made of ({@code src/frames.rs}).
     */
    String text() {
        StringBuilder out = new StringBuilder("signal: ").append(said()).append('\n');
        if (!abort.isEmpty()) {
            out.append("abort message: ").append(abort.trim().replace('\n', ' ')).append('\n');
        }
        out.append("thread: ").append(thread).append("\nbacktrace:\n");
        for (int n = 0; n < frames.size(); n++) {
            out.append("    ").append(line(n, frames.get(n))).append('\n');
        }
        return out.toString();
    }
}
