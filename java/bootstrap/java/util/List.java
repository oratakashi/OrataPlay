package java.util;

public interface List<E> extends Collection<E> {
    E get(int index);

    E set(int index, E value);

    void add(int index, E value);

    E remove(int index);

    boolean addAll(int index, Collection<? extends E> other);

    int indexOf(Object value);

    int lastIndexOf(Object value);

    ListIterator<E> listIterator();

    ListIterator<E> listIterator(int index);

    List<E> subList(int from, int to);

    default void sort(Comparator<? super E> order) {
        Object[] values = toArray();
        Arrays.sort(values, (Comparator) order);
        ListIterator<E> iterator = listIterator();
        for (Object value : values) {
            iterator.next();
            iterator.set((E) value);
        }
    }
}
