package java.lang;

public final class Character implements java.io.Serializable, Comparable<Character> {
    public static final Class<Character> TYPE = (Class<Character>) char[].class.getComponentType();
    public static final char MIN_VALUE = '\u0000';
    public static final char MAX_VALUE = '\uffff';
    public static final int MIN_RADIX = 2;
    public static final int MAX_RADIX = 36;
    private static final Character[] CACHE = new Character[128];

    private final char value;

    public Character(char value) {
        this.value = value;
    }

    public static Character valueOf(char value) {
        if (value >= 128) {
            return new Character(value);
        }
        Character cached = CACHE[value];
        if (cached == null) {
            cached = new Character(value);
            CACHE[value] = cached;
        }
        return cached;
    }

    private static native int changeCase(int codePoint, boolean upper);

    /** Bit 1 huruf, 2 angka, 4 huruf besar, 8 huruf kecil. */
    private static native int kind(int codePoint);

    public static char toUpperCase(char c) {
        return (char) changeCase(c, true);
    }

    public static char toLowerCase(char c) {
        return (char) changeCase(c, false);
    }

    public static int toUpperCase(int codePoint) {
        return changeCase(codePoint, true);
    }

    public static int toLowerCase(int codePoint) {
        return changeCase(codePoint, false);
    }

    public static boolean isLetter(int c) {
        return (kind(c) & 1) != 0;
    }

    public static boolean isDigit(int c) {
        return (kind(c) & 2) != 0;
    }

    public static boolean isLetterOrDigit(int c) {
        return (kind(c) & 3) != 0;
    }

    public static boolean isUpperCase(int c) {
        return (kind(c) & 4) != 0;
    }

    public static boolean isLowerCase(int c) {
        return (kind(c) & 8) != 0;
    }

    public static boolean isLetter(char c) {
        return isLetter((int) c);
    }

    public static boolean isDigit(char c) {
        return isDigit((int) c);
    }

    public static boolean isLetterOrDigit(char c) {
        return isLetterOrDigit((int) c);
    }

    public static boolean isUpperCase(char c) {
        return isUpperCase((int) c);
    }

    public static boolean isLowerCase(char c) {
        return isLowerCase((int) c);
    }

    public static boolean isWhitespace(int c) {
        return (c >= 9 && c <= 13) || (c >= 28 && c <= 32) || c == 0x1680 || c == 0x2028
                || c == 0x2029 || (c >= 0x2000 && c <= 0x200a && c != 0x2007) || c == 0x205f || c == 0x3000;
    }

    public static boolean isWhitespace(char c) {
        return isWhitespace((int) c);
    }

    public static boolean isSpaceChar(char c) {
        return c == ' ' || c == 0xa0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200a) || c == 0x2028
                || c == 0x2029 || c == 0x202f || c == 0x205f || c == 0x3000;
    }

    public static boolean isHighSurrogate(char c) {
        return c >= 0xd800 && c <= 0xdbff;
    }

    public static boolean isLowSurrogate(char c) {
        return c >= 0xdc00 && c <= 0xdfff;
    }

    public static boolean isSurrogate(char c) {
        return c >= 0xd800 && c <= 0xdfff;
    }

    public static boolean isSurrogatePair(char high, char low) {
        return isHighSurrogate(high) && isLowSurrogate(low);
    }

    public static boolean isSupplementaryCodePoint(int codePoint) {
        return codePoint >= 0x10000 && codePoint <= 0x10ffff;
    }

    public static int toCodePoint(char high, char low) {
        return 0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00);
    }

    public static int charCount(int codePoint) {
        return codePoint >= 0x10000 ? 2 : 1;
    }

    public static char[] toChars(int codePoint) {
        if (codePoint >= 0 && codePoint < 0x10000) {
            return new char[] {(char) codePoint};
        }
        if (!isSupplementaryCodePoint(codePoint)) {
            throw new IllegalArgumentException(
                    "Not a valid Unicode code point: 0x" + Integer.toHexString(codePoint).toUpperCase());
        }
        int rest = codePoint - 0x10000;
        return new char[] {(char) (0xd800 + (rest >> 10)), (char) (0xdc00 + (rest & 0x3ff))};
    }

    /** Hanya digit ASCII dan huruf Latin. */
    public static int digit(int c, int radix) {
        int value = -1;
        if (c >= '0' && c <= '9') {
            value = c - '0';
        } else if (c >= 'a' && c <= 'z') {
            value = c - 'a' + 10;
        } else if (c >= 'A' && c <= 'Z') {
            value = c - 'A' + 10;
        }
        return radix >= MIN_RADIX && radix <= MAX_RADIX && value < radix ? value : -1;
    }

    public static int digit(char c, int radix) {
        return digit((int) c, radix);
    }

    public static char forDigit(int digit, int radix) {
        if (digit < 0 || digit >= radix) {
            return 0;
        }
        return (char) (digit < 10 ? '0' + digit : 'a' + digit - 10);
    }

    public static String toString(char c) {
        return String.valueOf(c);
    }

    public static int compare(char a, char b) {
        return a - b;
    }

    public static int hashCode(char c) {
        return c;
    }

    public char charValue() {
        return value;
    }

    public int compareTo(Character other) {
        return value - other.value;
    }

    public boolean equals(Object other) {
        return other instanceof Character && ((Character) other).value == value;
    }

    public int hashCode() {
        return value;
    }

    public String toString() {
        return String.valueOf(value);
    }
}
