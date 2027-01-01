package java.lang;

import java.util.Iterator;
import java.util.Locale;

/** Karakternya disimpan runtime sesudah kedua field ini. */
public final class String implements java.io.Serializable, Comparable<String>, CharSequence {
    private final int count = 0;
    private int hash;

    /* `new String(...)` dijalankan VM sebagai `create` dengan parameter yang sama. */
    public String() {}

    public String(String original) {}

    public String(char[] value) {}

    public String(char[] value, int offset, int count) {}

    public String(int[] codePoints, int offset, int count) {}

    public String(StringBuilder builder) {}

    static String create() {
        return "";
    }

    static String create(String original) {
        return fromChars(original.toCharArray(), 0, original.length());
    }

    static String create(char[] value) {
        return fromChars(value, 0, value.length);
    }

    static String create(char[] value, int offset, int count) {
        checkRange(offset, count, value.length);
        return fromChars(value, offset, count);
    }

    static String create(int[] codePoints, int offset, int count) {
        checkRange(offset, count, codePoints.length);
        StringBuilder out = new StringBuilder();
        for (int i = offset; i < offset + count; i++) {
            out.appendCodePoint(codePoints[i]);
        }
        return out.toString();
    }

    static String create(StringBuilder builder) {
        return builder.toString();
    }

    private static void checkRange(int offset, int count, int length) {
        if (offset < 0 || count < 0 || offset > length - count) {
            throw new StringIndexOutOfBoundsException(
                    "Range [" + offset + ", " + offset + " + " + count + ") out of bounds for length " + length);
        }
    }

    static native String fromChars(char[] value, int offset, int count);

    public native int length();

    public native char charAt(int index);

    public native String intern();

    private native String changeCase(boolean upper);

    public boolean isEmpty() {
        return length() == 0;
    }

    public String toString() {
        return this;
    }

    public boolean equals(Object other) {
        if (this == other) {
            return true;
        }
        if (!(other instanceof String)) {
            return false;
        }
        String string = (String) other;
        int length = length();
        if (string.length() != length) {
            return false;
        }
        for (int i = 0; i < length; i++) {
            if (charAt(i) != string.charAt(i)) {
                return false;
            }
        }
        return true;
    }

    public boolean contentEquals(CharSequence other) {
        return equals(other.toString());
    }

    public int hashCode() {
        int h = hash;
        if (h == 0) {
            int length = length();
            for (int i = 0; i < length; i++) {
                h = 31 * h + charAt(i);
            }
            hash = h;
        }
        return h;
    }

    public int compareTo(String other) {
        int a = length();
        int b = other.length();
        for (int i = 0; i < a && i < b; i++) {
            int difference = charAt(i) - other.charAt(i);
            if (difference != 0) {
                return difference;
            }
        }
        return a - b;
    }

    private static int fold(char c) {
        return Character.toLowerCase(Character.toUpperCase(c));
    }

    public int compareToIgnoreCase(String other) {
        int a = length();
        int b = other.length();
        for (int i = 0; i < a && i < b; i++) {
            int difference = fold(charAt(i)) - fold(other.charAt(i));
            if (difference != 0) {
                return difference;
            }
        }
        return a - b;
    }

    public boolean equalsIgnoreCase(String other) {
        return other != null && other.length() == length() && compareToIgnoreCase(other) == 0;
    }

    public int indexOf(int c) {
        return indexOf(c, 0);
    }

    public int indexOf(int c, int from) {
        int length = length();
        for (int i = Math.max(from, 0); i < length; i++) {
            if (c >= 0x10000 ? codePointAt(i) == c : charAt(i) == c) {
                return i;
            }
        }
        return -1;
    }

    public int lastIndexOf(int c) {
        return lastIndexOf(c, length() - 1);
    }

    public int lastIndexOf(int c, int from) {
        for (int i = Math.min(from, length() - 1); i >= 0; i--) {
            if (c >= 0x10000 ? codePointAt(i) == c : charAt(i) == c) {
                return i;
            }
        }
        return -1;
    }

    public int indexOf(String part) {
        return indexOf(part, 0);
    }

    public int indexOf(String part, int from) {
        int last = length() - part.length();
        for (int i = Math.max(from, 0); i <= last; i++) {
            if (regionMatches(i, part, 0, part.length())) {
                return i;
            }
        }
        return part.length() == 0 ? length() : -1;
    }

    public int lastIndexOf(String part) {
        return lastIndexOf(part, length());
    }

    public int lastIndexOf(String part, int from) {
        for (int i = Math.min(from, length() - part.length()); i >= 0; i--) {
            if (regionMatches(i, part, 0, part.length())) {
                return i;
            }
        }
        return -1;
    }

    public boolean regionMatches(int from, String other, int otherFrom, int length) {
        return regionMatches(false, from, other, otherFrom, length);
    }

    public boolean regionMatches(boolean ignoreCase, int from, String other, int otherFrom, int length) {
        if (from < 0 || otherFrom < 0 || from > length() - (long) length
                || otherFrom > other.length() - (long) length) {
            return false;
        }
        for (int i = 0; i < length; i++) {
            char a = charAt(from + i);
            char b = other.charAt(otherFrom + i);
            if (a != b && !(ignoreCase && fold(a) == fold(b))) {
                return false;
            }
        }
        return true;
    }

    public boolean contains(CharSequence part) {
        return indexOf(part.toString()) >= 0;
    }

    public boolean startsWith(String prefix) {
        return startsWith(prefix, 0);
    }

    public boolean startsWith(String prefix, int from) {
        return regionMatches(from, prefix, 0, prefix.length());
    }

    public boolean endsWith(String suffix) {
        return startsWith(suffix, length() - suffix.length());
    }

    public String substring(int start) {
        return substring(start, length());
    }

    public String substring(int start, int end) {
        int length = length();
        if (start < 0 || end > length || start > end) {
            throw new StringIndexOutOfBoundsException(
                    "begin " + start + ", end " + end + ", length " + length);
        }
        if (start == 0 && end == length) {
            return this;
        }
        char[] chars = new char[end - start];
        getChars(start, end, chars, 0);
        return fromChars(chars, 0, chars.length);
    }

    public CharSequence subSequence(int start, int end) {
        return substring(start, end);
    }

    public void getChars(int start, int end, char[] target, int at) {
        for (int i = start; i < end; i++) {
            target[at++] = charAt(i);
        }
    }

    public char[] toCharArray() {
        char[] chars = new char[length()];
        getChars(0, chars.length, chars, 0);
        return chars;
    }

    public int codePointAt(int index) {
        char high = charAt(index);
        if (Character.isHighSurrogate(high) && index + 1 < length()) {
            char low = charAt(index + 1);
            if (Character.isLowSurrogate(low)) {
                return Character.toCodePoint(high, low);
            }
        }
        return high;
    }

    public int codePointCount(int start, int end) {
        int count = 0;
        for (int i = start; i < end; count++) {
            i += i + 1 < end ? Character.charCount(codePointAt(i)) : 1;
        }
        return count;
    }

    public String concat(String other) {
        return other.isEmpty() ? this : new StringBuilder(this).append(other).toString();
    }

    public String replace(char from, char to) {
        if (indexOf(from) < 0 || from == to) {
            return this;
        }
        char[] chars = toCharArray();
        for (int i = 0; i < chars.length; i++) {
            if (chars[i] == from) {
                chars[i] = to;
            }
        }
        return fromChars(chars, 0, chars.length);
    }

    public String replace(CharSequence from, CharSequence to) {
        String find = from.toString();
        String with = to.toString();
        StringBuilder out = new StringBuilder();
        int start = 0;
        int at = indexOf(find, 0);
        while (at >= 0) {
            out.append(substring(start, at)).append(with);
            start = at + find.length();
            if (find.isEmpty()) {
                if (at == length()) {
                    return out.toString();
                }
                out.append(charAt(at));
                start = at + 1;
                at = at + 1;
            } else {
                at = indexOf(find, start);
            }
        }
        return start == 0 && out.length() == 0 ? this : out.append(substring(start)).toString();
    }

    public String trim() {
        int start = 0;
        int end = length();
        while (start < end && charAt(start) <= ' ') {
            start++;
        }
        while (end > start && charAt(end - 1) <= ' ') {
            end--;
        }
        return substring(start, end);
    }

    public boolean isBlank() {
        for (int i = 0; i < length(); i++) {
            if (!Character.isWhitespace(charAt(i))) {
                return false;
            }
        }
        return true;
    }

    public String repeat(int times) {
        if (times < 0) {
            throw new IllegalArgumentException("count is negative: " + times);
        }
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < times; i++) {
            out.append(this);
        }
        return out.toString();
    }

    public String toUpperCase() {
        return changeCase(true);
    }

    public String toLowerCase() {
        return changeCase(false);
    }

    public String toUpperCase(Locale locale) {
        return changeCase(true);
    }

    public String toLowerCase(Locale locale) {
        return changeCase(false);
    }

    /** Hanya pemisah satu karakter biasa; regex belum ada. */
    public String[] split(String regex) {
        if (regex.length() != 1 || ".$|()[{^?*+\\".indexOf(regex.charAt(0)) >= 0) {
            throw new UnsupportedOperationException("java.lang.String.split dengan regex: " + regex);
        }
        java.util.ArrayList<String> parts = new java.util.ArrayList<>();
        int start = 0;
        for (int at = indexOf(regex, 0); at >= 0; at = indexOf(regex, start)) {
            parts.add(substring(start, at));
            start = at + 1;
        }
        if (start == 0) {
            return new String[] {this};
        }
        parts.add(substring(start));
        while (!parts.isEmpty() && parts.get(parts.size() - 1).isEmpty()) {
            parts.remove(parts.size() - 1);
        }
        return parts.toArray(new String[0]);
    }

    public static String join(CharSequence delimiter, CharSequence... parts) {
        return join(delimiter, java.util.Arrays.asList(parts));
    }

    public static String join(CharSequence delimiter, Iterable<? extends CharSequence> parts) {
        StringBuilder out = new StringBuilder();
        Iterator<? extends CharSequence> iterator = parts.iterator();
        while (iterator.hasNext()) {
            out.append(iterator.next());
            if (iterator.hasNext()) {
                out.append(delimiter);
            }
        }
        return out.toString();
    }

    public static String valueOf(Object value) {
        return value == null ? "null" : value.toString();
    }

    public static String valueOf(char[] value) {
        return fromChars(value, 0, value.length);
    }

    public static String valueOf(char[] value, int offset, int count) {
        return create(value, offset, count);
    }

    public static String copyValueOf(char[] value) {
        return valueOf(value);
    }

    public static String valueOf(boolean value) {
        return value ? "true" : "false";
    }

    public static String valueOf(char value) {
        return fromChars(new char[] {value}, 0, 1);
    }

    public static String valueOf(int value) {
        return Integer.toString(value);
    }

    public static String valueOf(long value) {
        return Long.toString(value);
    }

    public static String valueOf(float value) {
        return Float.toString(value);
    }

    public static String valueOf(double value) {
        return Double.toString(value);
    }
}
