package java.util;

import java.util.function.BiFunction;
import java.util.function.Function;

/**
 * Tabel berantai dengan urutan iterasi seperti JDK selama satu bucket tidak menjadi pohon:
 * kapasitas pangkat dua, faktor muat 0.75, dan entri baru di ujung rantai.
 */
public class HashMap<K, V> extends AbstractMap<K, V> implements Cloneable, java.io.Serializable {
    static class Node<K, V> implements Map.Entry<K, V> {
        final int hash;
        final K key;
        V value;
        Node<K, V> next;
        /* Urutan sisip, dipakai LinkedHashMap. */
        Node<K, V> before;
        Node<K, V> after;

        Node(int hash, K key, V value) {
            this.hash = hash;
            this.key = key;
            this.value = value;
        }

        public K getKey() {
            return key;
        }

        public V getValue() {
            return value;
        }

        public V setValue(V newValue) {
            V old = value;
            value = newValue;
            return old;
        }

        public boolean equals(Object other) {
            if (!(other instanceof Map.Entry)) {
                return false;
            }
            Map.Entry<?, ?> entry = (Map.Entry<?, ?>) other;
            return Objects.equals(key, entry.getKey()) && Objects.equals(value, entry.getValue());
        }

        public int hashCode() {
            return Objects.hashCode(key) ^ Objects.hashCode(value);
        }

        public String toString() {
            return key + "=" + value;
        }
    }

    private Node<K, V>[] table;
    private int size;
    int modCount;

    public HashMap() {
        this(16);
    }

    public HashMap(int capacity) {
        if (capacity < 0) {
            throw new IllegalArgumentException("Illegal initial capacity: " + capacity);
        }
        int length = 1;
        while (length < capacity && length < 1 << 30) {
            length <<= 1;
        }
        table = (Node<K, V>[]) new Node[length];
    }

    public HashMap(int capacity, float loadFactor) {
        this(capacity);
    }

    public HashMap(Map<? extends K, ? extends V> other) {
        this(Math.max((int) (other.size() / 0.75f) + 1, 16));
        putAll(other);
    }

    private static int spread(Object key) {
        if (key == null) {
            return 0;
        }
        int h = key.hashCode();
        return h ^ (h >>> 16);
    }

    final Node<K, V> find(Object key) {
        int hash = spread(key);
        for (Node<K, V> node = table[hash & (table.length - 1)]; node != null; node = node.next) {
            if (node.hash == hash && Objects.equals(key, node.key)) {
                return node;
            }
        }
        return null;
    }

    public int size() {
        return size;
    }

    public boolean containsKey(Object key) {
        return find(key) != null;
    }

    public boolean containsValue(Object value) {
        for (Node<K, V> node = first(); node != null; node = following(node)) {
            if (Objects.equals(value, node.value)) {
                return true;
            }
        }
        return false;
    }

    public V get(Object key) {
        Node<K, V> node = find(key);
        return node == null ? null : node.value;
    }

    public V put(K key, V value) {
        Node<K, V> found = find(key);
        if (found != null) {
            return found.setValue(value);
        }
        Node<K, V> node = new Node<>(spread(key), key, value);
        append(table, node);
        added(node);
        modCount++;
        if (++size > table.length - (table.length >> 2)) {
            grow();
        }
        return null;
    }

    /* `merge` dan `computeIfAbsent` milik JDK menaruh entri baru di depan rantai, dan
     * memperbesar tabel sebelum menyisipkan. Urutan iterasinya mengikuti itu. */
    private void prepend(K key, V value) {
        Node<K, V> node = new Node<>(spread(key), key, value);
        int index = node.hash & (table.length - 1);
        node.next = table[index];
        table[index] = node;
        added(node);
        modCount++;
        size++;
    }

    private void growIfOver() {
        if (size > table.length - (table.length >> 2)) {
            grow();
        }
    }

    public V computeIfAbsent(K key, Function<? super K, ? extends V> compute) {
        growIfOver();
        Node<K, V> node = find(key);
        if (node != null && node.value != null) {
            return node.value;
        }
        V value = compute.apply(key);
        if (value != null) {
            if (node != null) {
                node.value = value;
            } else {
                prepend(key, value);
            }
        }
        return value;
    }

    public V merge(K key, V value, BiFunction<? super V, ? super V, ? extends V> combine) {
        growIfOver();
        Node<K, V> node = find(key);
        if (node == null) {
            prepend(key, value);
            return value;
        }
        V result = node.value == null ? value : combine.apply(node.value, value);
        if (result == null) {
            unlink(node);
        } else {
            node.value = result;
        }
        return result;
    }

    private static <K, V> void append(Node<K, V>[] target, Node<K, V> node) {
        int index = node.hash & (target.length - 1);
        node.next = null;
        if (target[index] == null) {
            target[index] = node;
            return;
        }
        Node<K, V> tail = target[index];
        while (tail.next != null) {
            tail = tail.next;
        }
        tail.next = node;
    }

    private void grow() {
        Node<K, V>[] larger = (Node<K, V>[]) new Node[table.length << 1];
        for (Node<K, V> node : table) {
            while (node != null) {
                Node<K, V> next = node.next;
                append(larger, node);
                node = next;
            }
        }
        table = larger;
    }

    public V remove(Object key) {
        Node<K, V> node = find(key);
        if (node == null) {
            return null;
        }
        unlink(node);
        return node.value;
    }

    final void unlink(Node<K, V> node) {
        int index = node.hash & (table.length - 1);
        if (table[index] == node) {
            table[index] = node.next;
        } else {
            Node<K, V> previous = table[index];
            while (previous.next != node) {
                previous = previous.next;
            }
            previous.next = node.next;
        }
        removed(node);
        size--;
        modCount++;
    }

    public void clear() {
        for (int i = 0; i < table.length; i++) {
            table[i] = null;
        }
        size = 0;
        modCount++;
    }

    public Object clone() {
        return new HashMap<K, V>(this);
    }

    void added(Node<K, V> node) {}

    void removed(Node<K, V> node) {}

    private Node<K, V> fromBucket(int index) {
        for (; index < table.length; index++) {
            if (table[index] != null) {
                return table[index];
            }
        }
        return null;
    }

    Node<K, V> first() {
        return fromBucket(0);
    }

    Node<K, V> following(Node<K, V> node) {
        return node.next != null ? node.next : fromBucket((node.hash & (table.length - 1)) + 1);
    }

    private abstract class Walker<T> implements Iterator<T> {
        private Node<K, V> next = first();
        private Node<K, V> current;
        private int expected = modCount;

        public final boolean hasNext() {
            return next != null;
        }

        final Node<K, V> advance() {
            if (modCount != expected) {
                throw new ConcurrentModificationException();
            }
            if (next == null) {
                throw new NoSuchElementException();
            }
            current = next;
            next = following(current);
            return current;
        }

        public final void remove() {
            if (current == null) {
                throw new IllegalStateException();
            }
            if (modCount != expected) {
                throw new ConcurrentModificationException();
            }
            unlink(current);
            current = null;
            expected = modCount;
        }
    }

    private final class Keys extends Walker<K> {
        public K next() {
            return advance().key;
        }
    }

    private final class Values extends Walker<V> {
        public V next() {
            return advance().value;
        }
    }

    private final class Entries extends Walker<Map.Entry<K, V>> {
        public Map.Entry<K, V> next() {
            return advance();
        }
    }

    public Set<K> keySet() {
        return new AbstractSet<K>() {
            public int size() {
                return size;
            }

            public boolean contains(Object key) {
                return containsKey(key);
            }

            public Iterator<K> iterator() {
                return new Keys();
            }

            public void clear() {
                HashMap.this.clear();
            }
        };
    }

    public Collection<V> values() {
        return new AbstractCollection<V>() {
            public int size() {
                return size;
            }

            public Iterator<V> iterator() {
                return new Values();
            }
        };
    }

    public Set<Map.Entry<K, V>> entrySet() {
        return new AbstractSet<Map.Entry<K, V>>() {
            public int size() {
                return size;
            }

            public Iterator<Map.Entry<K, V>> iterator() {
                return new Entries();
            }
        };
    }
}
