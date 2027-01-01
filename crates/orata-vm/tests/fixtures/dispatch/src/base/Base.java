package base;

public class Base {
    /** Package-private: tidak bisa ditimpa dari paket lain. */
    String hidden() { return "base/Base"; }
    public String who() { return "base/Base"; }
    protected String guarded() { return "base/Base"; }
    public static String callHidden(Base target) { return target.hidden(); }
}
