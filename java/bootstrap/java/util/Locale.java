package java.util;

/** Hanya penanda: perubahan huruf selalu memakai aturan tanpa locale. */
public final class Locale {
    public static final Locale ROOT = new Locale();
    public static final Locale US = new Locale();

    private Locale() {}
}
