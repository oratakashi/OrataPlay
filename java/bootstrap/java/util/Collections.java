package java.util;

public class Collections {
    /* `d8` mengubah `emptyList()` dan kawan-kawan menjadi pembacaan field ini. */
    public static final List EMPTY_LIST = new Fixed<Object>(new Object[0]);
    public static final Set EMPTY_SET = new LinkedHashSet<Object>();
    public static final Map EMPTY_MAP = new LinkedHashMap<Object, Object>();

    private Collections() {}

    public static <T extends Comparable<? super T>> void sort(List<T> list) {
        list.sort(null);
    }

    public static <T> void sort(List<T> list, Comparator<? super T> order) {
        list.sort(order);
    }

    public static void swap(List<?> list, int a, int b) {
        List<Object> values = (List<Object>) list;
        values.set(a, values.set(b, values.get(a)));
    }

    public static void reverse(List<?> list) {
        for (int i = 0, j = list.size() - 1; i < j; i++, j--) {
            swap(list, i, j);
        }
    }

    public static <T> Comparator<T> reverseOrder() {
        return (Comparator<T>) new Comparators.Reversed<Comparable<Object>>(Comparators.Natural.INSTANCE);
    }

    public static <T> Comparator<T> reverseOrder(Comparator<T> order) {
        return order == null ? Collections.<T>reverseOrder() : new Comparators.Reversed<T>(order);
    }

    public static <T extends Object & Comparable<? super T>> T max(Collection<? extends T> values) {
        T best = null;
        for (T value : values) {
            if (best == null || value.compareTo(best) > 0) {
                best = value;
            }
        }
        if (best == null) {
            throw new NoSuchElementException();
        }
        return best;
    }

    public static <T extends Object & Comparable<? super T>> T min(Collection<? extends T> values) {
        T best = null;
        for (T value : values) {
            if (best == null || value.compareTo(best) < 0) {
                best = value;
            }
        }
        if (best == null) {
            throw new NoSuchElementException();
        }
        return best;
    }

    public static <T> boolean addAll(Collection<? super T> target, T... values) {
        boolean changed = false;
        for (T value : values) {
            changed |= target.add(value);
        }
        return changed;
    }

    private static final class Fixed<E> extends AbstractList<E> implements RandomAccess {
        private final Object[] values;

        Fixed(Object[] values) {
            this.values = values;
        }

        public int size() {
            return values.length;
        }

        public E get(int index) {
            return (E) values[index];
        }
    }

    public static <T> List<T> emptyList() {
        return new Fixed<T>(new Object[0]);
    }

    public static <T> List<T> singletonList(T value) {
        return new Fixed<T>(new Object[] {value});
    }

    public static <T> List<T> unmodifiableList(List<? extends T> list) {
        return new Fixed<T>(list.toArray());
    }

    public static <T> Set<T> emptySet() {
        return new LinkedHashSet<T>();
    }

    public static <T> Set<T> singleton(T value) {
        Set<T> set = new LinkedHashSet<T>();
        set.add(value);
        return set;
    }

    public static <K, V> Map<K, V> emptyMap() {
        return new LinkedHashMap<K, V>();
    }

    public static <K, V> Map<K, V> singletonMap(K key, V value) {
        Map<K, V> map = new LinkedHashMap<K, V>();
        map.put(key, value);
        return map;
    }
}
