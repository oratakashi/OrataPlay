package java.util;

public abstract class AbstractSet<E> extends AbstractCollection<E> implements Set<E> {
    protected AbstractSet() {}

    public boolean equals(Object other) {
        if (other == this) {
            return true;
        }
        if (!(other instanceof Set)) {
            return false;
        }
        Set<?> set = (Set<?>) other;
        return set.size() == size() && containsAll(set);
    }

    public int hashCode() {
        int hash = 0;
        for (E item : this) {
            hash += Objects.hashCode(item);
        }
        return hash;
    }
}
