package java.util;

public abstract class AbstractList<E> extends AbstractCollection<E> implements List<E> {
    protected transient int modCount;

    protected AbstractList() {}

    public boolean add(E value) {
        add(size(), value);
        return true;
    }

    public void add(int index, E value) {
        throw new UnsupportedOperationException();
    }

    public E set(int index, E value) {
        throw new UnsupportedOperationException();
    }

    public E remove(int index) {
        throw new UnsupportedOperationException();
    }

    public boolean addAll(int index, Collection<? extends E> other) {
        boolean changed = false;
        for (E item : other) {
            add(index++, item);
            changed = true;
        }
        return changed;
    }

    public int indexOf(Object value) {
        for (int i = 0; i < size(); i++) {
            if (Objects.equals(value, get(i))) {
                return i;
            }
        }
        return -1;
    }

    public int lastIndexOf(Object value) {
        for (int i = size() - 1; i >= 0; i--) {
            if (Objects.equals(value, get(i))) {
                return i;
            }
        }
        return -1;
    }

    public boolean contains(Object value) {
        return indexOf(value) >= 0;
    }

    public void clear() {
        for (int i = size() - 1; i >= 0; i--) {
            remove(i);
        }
    }

    public Iterator<E> iterator() {
        return new Cursor(0);
    }

    public ListIterator<E> listIterator() {
        return new Cursor(0);
    }

    public ListIterator<E> listIterator(int index) {
        checkPosition(index);
        return new Cursor(index);
    }

    /** Salinan, bukan tampilan. */
    public List<E> subList(int from, int to) {
        if (from < 0 || to > size() || from > to) {
            throw new IndexOutOfBoundsException("fromIndex: " + from + " toIndex: " + to + " size: " + size());
        }
        ArrayList<E> part = new ArrayList<>(to - from);
        for (int i = from; i < to; i++) {
            part.add(get(i));
        }
        return part;
    }

    final void checkPosition(int index) {
        if (index < 0 || index > size()) {
            throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size());
        }
    }

    public boolean equals(Object other) {
        if (other == this) {
            return true;
        }
        if (!(other instanceof List)) {
            return false;
        }
        Iterator<?> theirs = ((List<?>) other).iterator();
        for (E item : this) {
            if (!theirs.hasNext() || !Objects.equals(item, theirs.next())) {
                return false;
            }
        }
        return !theirs.hasNext();
    }

    public int hashCode() {
        int hash = 1;
        for (E item : this) {
            hash = 31 * hash + Objects.hashCode(item);
        }
        return hash;
    }

    /** Iterator gagal cepat, seperti JDK. */
    private final class Cursor implements ListIterator<E> {
        private int next;
        private int last = -1;
        private int expected = modCount;

        Cursor(int start) {
            next = start;
        }

        private void check() {
            if (modCount != expected) {
                throw new ConcurrentModificationException();
            }
        }

        public boolean hasNext() {
            return next != size();
        }

        public E next() {
            check();
            if (next >= size()) {
                throw new NoSuchElementException();
            }
            last = next++;
            return get(last);
        }

        public boolean hasPrevious() {
            return next != 0;
        }

        public E previous() {
            check();
            if (next <= 0) {
                throw new NoSuchElementException();
            }
            last = --next;
            return get(last);
        }

        public int nextIndex() {
            return next;
        }

        public int previousIndex() {
            return next - 1;
        }

        public void remove() {
            if (last < 0) {
                throw new IllegalStateException();
            }
            check();
            AbstractList.this.remove(last);
            if (last < next) {
                next--;
            }
            last = -1;
            expected = modCount;
        }

        public void set(E value) {
            if (last < 0) {
                throw new IllegalStateException();
            }
            check();
            AbstractList.this.set(last, value);
            expected = modCount;
        }

        public void add(E value) {
            check();
            AbstractList.this.add(next++, value);
            last = -1;
            expected = modCount;
        }
    }
}
