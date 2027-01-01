package java.lang;

public class Throwable implements java.io.Serializable {
    private String detailMessage;
    private Throwable cause;

    public Throwable() {}

    public Throwable(String message) {
        detailMessage = message;
    }

    public String getMessage() {
        return detailMessage;
    }
}
