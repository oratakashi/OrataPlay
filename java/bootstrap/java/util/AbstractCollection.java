package java.util;

public abstract class AbstractCollection<E> implements Collection<E> {
    protected AbstractCollection() {}

    public boolean isEmpty() {
        return size() == 0;
    }

    public boolean contains(Object value) {
        for (E item : this) {
            if (Objects.equals(value, item)) {
                return true;
            }
        }
        return false;
    }

    public Object[] toArray() {
        Object[] values = new Object[size()];
        int at = 0;
        for (E item : this) {
            values[at++] = item;
        }
        return values;
    }

    public <T> T[] toArray(T[] target) {
        int size = size();
        if (target.length < size) {
            target = (T[]) java.lang.reflect.Array.newInstance(target.getClass().getComponentType(), size);
        } else if (target.length > size) {
            target[size] = null;
        }
        Object[] out = target;
        int at = 0;
        for (E item : this) {
            out[at++] = item;
        }
        return target;
    }

    public boolean add(E value) {
        throw new UnsupportedOperationException();
    }

    public boolean remove(Object value) {
        for (Iterator<E> iterator = iterator(); iterator.hasNext(); ) {
            if (Objects.equals(value, iterator.next())) {
                iterator.remove();
                return true;
            }
        }
        return false;
    }

    public boolean containsAll(Collection<?> other) {
        for (Object item : other) {
            if (!contains(item)) {
                return false;
            }
        }
        return true;
    }

    public boolean addAll(Collection<? extends E> other) {
        boolean changed = false;
        for (E item : other) {
            changed |= add(item);
        }
        return changed;
    }

    public boolean removeAll(Collection<?> other) {
        return removeMatching(other, true);
    }

    public boolean retainAll(Collection<?> other) {
        return removeMatching(other, false);
    }

    private boolean removeMatching(Collection<?> other, boolean present) {
        boolean changed = false;
        for (Iterator<E> iterator = iterator(); iterator.hasNext(); ) {
            if (other.contains(iterator.next()) == present) {
                iterator.remove();
                changed = true;
            }
        }
        return changed;
    }

    public void clear() {
        for (Iterator<E> iterator = iterator(); iterator.hasNext(); ) {
            iterator.next();
            iterator.remove();
        }
    }

    public String toString() {
        StringBuilder out = new StringBuilder("[");
        for (E item : this) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(item == this ? "(this Collection)" : String.valueOf(item));
        }
        return out.append(']').toString();
    }
}
