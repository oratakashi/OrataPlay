package java.lang;

public class Throwable implements java.io.Serializable {
    private String detailMessage;
    private Throwable cause;
    /** Diisi VM: pasangan method dan posisi instruksi, dari frame teratas. */
    private transient Object backtrace;

    public Throwable() {
        fillInStackTrace();
    }

    public Throwable(String message) {
        fillInStackTrace();
        detailMessage = message;
    }

    public Throwable(String message, Throwable cause) {
        this(message);
        this.cause = cause;
    }

    public String getMessage() {
        return detailMessage;
    }

    public Throwable getCause() {
        return cause;
    }

    public native Throwable fillInStackTrace();
}
