package java.lang;

public class Throwable implements java.io.Serializable {
    private String detailMessage;
    private Throwable cause;
    /** Diisi VM: pasangan method dan posisi instruksi, dari frame teratas. */
    private transient Object backtrace;
    private Throwable[] suppressed;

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

    public Throwable(Throwable cause) {
        this(cause == null ? null : cause.toString(), cause);
    }

    public String getMessage() {
        return detailMessage;
    }

    public String getLocalizedMessage() {
        return getMessage();
    }

    public Throwable getCause() {
        return cause;
    }

    public Throwable initCause(Throwable newCause) {
        if (cause != null) {
            throw new IllegalStateException("Can't overwrite cause");
        }
        if (newCause == this) {
            throw new IllegalArgumentException("Self-causation not permitted");
        }
        cause = newCause;
        return this;
    }

    public final void addSuppressed(Throwable other) {
        if (other == this) {
            throw new IllegalArgumentException("Self-suppression not permitted", other);
        }
        if (other == null) {
            throw new NullPointerException("Cannot suppress a null exception.");
        }
        Throwable[] old = getSuppressed();
        suppressed = new Throwable[old.length + 1];
        System.arraycopy(old, 0, suppressed, 0, old.length);
        suppressed[old.length] = other;
    }

    public final Throwable[] getSuppressed() {
        return suppressed == null ? new Throwable[0] : (Throwable[]) suppressed.clone();
    }

    public String toString() {
        String name = getClass().getName();
        String message = getLocalizedMessage();
        return message == null ? name : name + ": " + message;
    }

    /** shortcut: tanpa baris frame; `java/bootstrap` diganti `core-oj` di P2-03. */
    public void printStackTrace() {
        System.err.println(this);
    }

    public native Throwable fillInStackTrace();
}
