package java.lang;

/** Kelas bootstrap untuk tes. Nama dan tipe field mengikuti ADR 0001. */
public class Object {
    private transient Class<?> shadow$_klass_;
    private transient int shadow$_monitor_;

    public Object() {}

    public native int hashCode();

    public final native Class<?> getClass();

    public final native void notify();

    public final native void notifyAll();

    public final void wait() throws InterruptedException {
        wait(0L);
    }

    public final native void wait(long millis) throws InterruptedException;

    /** Kelas yang menimpanya diantrekan GC sebelum dibebaskan. */
    protected void finalize() throws Throwable {}

    public boolean equals(Object other) {
        return this == other;
    }

    public String toString() {
        return getClass().getName() + "@" + Integer.toHexString(hashCode());
    }

    protected native Object clone() throws CloneNotSupportedException;
}
