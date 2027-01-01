package java.lang;

import java.io.PrintStream;

public final class System {
    public static final PrintStream out = new PrintStream(1);
    public static final PrintStream err = new PrintStream(2);

    private System() {}

    /** Menulis ke stdout (1) atau stderr (2) sebagai UTF-8. */
    public static native void write(int stream, String text);

    public static native void arraycopy(Object source, int from, Object target, int to, int length);

    public static native int identityHashCode(Object object);

    public static native long currentTimeMillis();

    public static native long nanoTime();

    public static native void exit(int status);

    public static String lineSeparator() {
        return "\n";
    }
}
