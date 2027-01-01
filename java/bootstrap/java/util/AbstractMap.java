package java.util;

public abstract class AbstractMap<K, V> implements Map<K, V> {
    protected AbstractMap() {}

    public boolean isEmpty() {
        return size() == 0;
    }

    public void putAll(Map<? extends K, ? extends V> other) {
        for (Map.Entry<? extends K, ? extends V> entry : other.entrySet()) {
            put(entry.getKey(), entry.getValue());
        }
    }

    public boolean equals(Object other) {
        if (other == this) {
            return true;
        }
        if (!(other instanceof Map) || ((Map<?, ?>) other).size() != size()) {
            return false;
        }
        Map<?, ?> map = (Map<?, ?>) other;
        for (Map.Entry<K, V> entry : entrySet()) {
            Object theirs = map.get(entry.getKey());
            if (!Objects.equals(entry.getValue(), theirs)
                    || (theirs == null && !map.containsKey(entry.getKey()))) {
                return false;
            }
        }
        return true;
    }

    public int hashCode() {
        int hash = 0;
        for (Map.Entry<K, V> entry : entrySet()) {
            hash += entry.hashCode();
        }
        return hash;
    }

    public String toString() {
        StringBuilder out = new StringBuilder("{");
        for (Map.Entry<K, V> entry : entrySet()) {
            if (out.length() > 1) {
                out.append(", ");
            }
            K key = entry.getKey();
            V value = entry.getValue();
            out.append(key == this ? "(this Map)" : String.valueOf(key));
            out.append('=');
            out.append(value == this ? "(this Map)" : String.valueOf(value));
        }
        return out.append('}').toString();
    }
}
