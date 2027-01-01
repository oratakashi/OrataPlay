package java.util;

import java.util.function.Predicate;

public interface Collection<E> extends Iterable<E> {
    int size();

    boolean isEmpty();

    boolean contains(Object value);

    Object[] toArray();

    <T> T[] toArray(T[] target);

    boolean add(E value);

    boolean remove(Object value);

    boolean containsAll(Collection<?> other);

    boolean addAll(Collection<? extends E> other);

    boolean removeAll(Collection<?> other);

    boolean retainAll(Collection<?> other);

    void clear();

    default boolean removeIf(Predicate<? super E> filter) {
        boolean changed = false;
        for (Iterator<E> iterator = iterator(); iterator.hasNext(); ) {
            if (filter.test(iterator.next())) {
                iterator.remove();
                changed = true;
            }
        }
        return changed;
    }
}
