package java.util;

public class LinkedHashMap<K, V> extends HashMap<K, V> {
    private transient Node<K, V> head;
    private transient Node<K, V> tail;

    public LinkedHashMap() {}

    public LinkedHashMap(int capacity) {
        super(capacity);
    }

    public LinkedHashMap(int capacity, float loadFactor) {
        super(capacity);
    }

    public LinkedHashMap(Map<? extends K, ? extends V> other) {
        super(Math.max((int) (other.size() / 0.75f) + 1, 16));
        putAll(other);
    }

    void added(Node<K, V> node) {
        node.before = tail;
        if (tail == null) {
            head = node;
        } else {
            tail.after = node;
        }
        tail = node;
    }

    /* `after` milik node yang dibuang dibiarkan, supaya iterator bisa lanjut. */
    void removed(Node<K, V> node) {
        if (node.before == null) {
            head = node.after;
        } else {
            node.before.after = node.after;
        }
        if (node.after == null) {
            tail = node.before;
        } else {
            node.after.before = node.before;
        }
    }

    public void clear() {
        super.clear();
        head = null;
        tail = null;
    }

    Node<K, V> first() {
        return head;
    }

    Node<K, V> following(Node<K, V> node) {
        return node.after;
    }
}
