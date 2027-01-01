package java.lang;

/** Kelas bootstrap untuk tes. Nama dan tipe field mengikuti ADR 0001. */
public class Object {
    private transient Class<?> shadow$_klass_;
    private transient int shadow$_monitor_;

    public Object() {}

    public native int hashCode();

    /** Kelas yang menimpanya diantrekan GC sebelum dibebaskan. */
    protected void finalize() throws Throwable {}

    public boolean equals(Object other) {
        return this == other;
    }
}
