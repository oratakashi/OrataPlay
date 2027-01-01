package java.lang;

public final class StringBuilder implements CharSequence, Appendable, java.io.Serializable {
    private char[] value;
    private int length;

    public StringBuilder() {
        value = new char[16];
    }

    public StringBuilder(int capacity) {
        value = new char[capacity];
    }

    public StringBuilder(String text) {
        value = new char[text.length() + 16];
        append(text);
    }

    public StringBuilder(CharSequence text) {
        value = new char[text.length() + 16];
        append(text);
    }

    private void reserve(int extra) {
        int needed = length + extra;
        if (needed < 0) {
            throw new OutOfMemoryError();
        }
        if (needed > value.length) {
            char[] larger = new char[Math.max(needed, value.length * 2 + 2)];
            System.arraycopy(value, 0, larger, 0, length);
            value = larger;
        }
    }

    private void checkIndex(int index, int limit) {
        if (index < 0 || index >= limit) {
            throw new StringIndexOutOfBoundsException("index " + index + ", length " + length);
        }
    }

    public int length() {
        return length;
    }

    public boolean isEmpty() {
        return length == 0;
    }

    public char charAt(int index) {
        checkIndex(index, length);
        return value[index];
    }

    public void setCharAt(int index, char c) {
        checkIndex(index, length);
        value[index] = c;
    }

    public void setLength(int newLength) {
        checkIndex(newLength, Integer.MAX_VALUE);
        if (newLength > length) {
            reserve(newLength - length);
            for (int i = length; i < newLength; i++) {
                value[i] = 0;
            }
        }
        length = newLength;
    }

    public StringBuilder append(char c) {
        reserve(1);
        value[length++] = c;
        return this;
    }

    public StringBuilder append(String text) {
        if (text == null) {
            text = "null";
        }
        int count = text.length();
        reserve(count);
        text.getChars(0, count, value, length);
        length += count;
        return this;
    }

    public StringBuilder append(CharSequence text) {
        if (text == null) {
            return append("null");
        }
        return append(text, 0, text.length());
    }

    public StringBuilder append(CharSequence text, int start, int end) {
        if (text == null) {
            text = "null";
        }
        if (start < 0 || end > text.length() || start > end) {
            throw new IndexOutOfBoundsException("start " + start + ", end " + end + ", length " + text.length());
        }
        reserve(end - start);
        for (int i = start; i < end; i++) {
            value[length++] = text.charAt(i);
        }
        return this;
    }

    public StringBuilder append(Object other) {
        return append(String.valueOf(other));
    }

    public StringBuilder append(char[] chars) {
        return append(chars, 0, chars.length);
    }

    public StringBuilder append(char[] chars, int offset, int count) {
        reserve(count);
        System.arraycopy(chars, offset, value, length, count);
        length += count;
        return this;
    }

    public StringBuilder append(boolean other) {
        return append(String.valueOf(other));
    }

    public StringBuilder append(int other) {
        return append(Integer.toString(other));
    }

    public StringBuilder append(long other) {
        return append(Long.toString(other));
    }

    public StringBuilder append(float other) {
        return append(Float.toString(other));
    }

    public StringBuilder append(double other) {
        return append(Double.toString(other));
    }

    public StringBuilder appendCodePoint(int codePoint) {
        for (char c : Character.toChars(codePoint)) {
            append(c);
        }
        return this;
    }

    public StringBuilder deleteCharAt(int index) {
        checkIndex(index, length);
        return delete(index, index + 1);
    }

    public StringBuilder delete(int start, int end) {
        if (end > length) {
            end = length;
        }
        if (start < 0 || start > end) {
            throw new StringIndexOutOfBoundsException("start " + start + ", end " + end + ", length " + length);
        }
        System.arraycopy(value, end, value, start, length - end);
        length -= end - start;
        return this;
    }

    public StringBuilder insert(int at, String text) {
        checkIndex(at, length + 1);
        if (text == null) {
            text = "null";
        }
        int count = text.length();
        reserve(count);
        System.arraycopy(value, at, value, at + count, length - at);
        text.getChars(0, count, value, at);
        length += count;
        return this;
    }

    public StringBuilder insert(int at, char c) {
        return insert(at, String.valueOf(c));
    }

    public StringBuilder insert(int at, int number) {
        return insert(at, String.valueOf(number));
    }

    public StringBuilder insert(int at, Object other) {
        return insert(at, String.valueOf(other));
    }

    private void swap(int a, int b) {
        char c = value[a];
        value[a] = value[b];
        value[b] = c;
    }

    /** Pasangan surrogate tetap utuh. */
    public StringBuilder reverse() {
        for (int i = 0, j = length - 1; i < j; i++, j--) {
            swap(i, j);
        }
        for (int i = 0; i + 1 < length; i++) {
            if (Character.isLowSurrogate(value[i]) && Character.isHighSurrogate(value[i + 1])) {
                swap(i, i + 1);
                i++;
            }
        }
        return this;
    }

    public int indexOf(String part) {
        return toString().indexOf(part);
    }

    public int lastIndexOf(String part) {
        return toString().lastIndexOf(part);
    }

    public String substring(int start) {
        return toString().substring(start);
    }

    public String substring(int start, int end) {
        return toString().substring(start, end);
    }

    public CharSequence subSequence(int start, int end) {
        return substring(start, end);
    }

    public String toString() {
        return String.fromChars(value, 0, length);
    }
}
