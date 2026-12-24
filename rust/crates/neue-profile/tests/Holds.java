import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/** The lock as `InstanceLock.kt` takes it: "taken" or "held" on one line, then kept until its input ends. */
class Holds {
    public static void main(String[] args) throws Exception {
        var channel = FileChannel.open(Path.of(args[0]), StandardOpenOption.CREATE, StandardOpenOption.WRITE);
        System.out.println(channel.tryLock() == null ? "held" : "taken");
        System.out.flush();
        while (System.in.read() >= 0) { }
    }
}
