package java.io;

/** Hanya stdout dan stderr, selalu UTF-8. */
public class PrintStream implements Appendable {
    private final int stream;

    public PrintStream(int stream) {
        this.stream = stream;
    }

    private void write(String text) {
        System.write(stream, text);
    }

    public void print(String value) {
        write(String.valueOf(value));
    }

    public void print(Object value) {
        write(String.valueOf(value));
    }

    public void print(char[] value) {
        write(String.valueOf(value));
    }

    public void print(boolean value) {
        write(String.valueOf(value));
    }

    public void print(char value) {
        write(String.valueOf(value));
    }

    public void print(int value) {
        write(String.valueOf(value));
    }

    public void print(long value) {
        write(String.valueOf(value));
    }

    public void print(float value) {
        write(String.valueOf(value));
    }

    public void print(double value) {
        write(String.valueOf(value));
    }

    public void println() {
        write("\n");
    }

    public void println(String value) {
        write(String.valueOf(value) + "\n");
    }

    public void println(Object value) {
        println(String.valueOf(value));
    }

    public void println(char[] value) {
        println(String.valueOf(value));
    }

    public void println(boolean value) {
        println(String.valueOf(value));
    }

    public void println(char value) {
        println(String.valueOf(value));
    }

    public void println(int value) {
        println(String.valueOf(value));
    }

    public void println(long value) {
        println(String.valueOf(value));
    }

    public void println(float value) {
        println(String.valueOf(value));
    }

    public void println(double value) {
        println(String.valueOf(value));
    }

    public PrintStream append(CharSequence text) {
        print(String.valueOf(text));
        return this;
    }

    public PrintStream append(CharSequence text, int start, int end) {
        return append((text == null ? "null" : text).subSequence(start, end));
    }

    public PrintStream append(char c) {
        print(c);
        return this;
    }

    public void flush() {}
}
