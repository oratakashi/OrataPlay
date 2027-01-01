package base;

/** Memperluas akses, sehingga paket lain bisa menimpa lewat kelas ini. */
public class Widened extends Base {
    @Override public String hidden() { return "base/Widened"; }
}
