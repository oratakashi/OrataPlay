package java.util;

public class ArrayList<E> extends AbstractList<E> implements RandomAccess, Cloneable, java.io.Serializable {
    private Object[] values;
    private int size;

    public ArrayList() {
        values = new Object[10];
    }

    public ArrayList(int capacity) {
        if (capacity < 0) {
            throw new IllegalArgumentException("Illegal Capacity: " + capacity);
        }
        values = new Object[capacity];
    }

    public ArrayList(Collection<? extends E> other) {
        values = other.toArray();
        size = values.length;
        if (values.getClass() != Object[].class) {
            values = Arrays.copyOf(values, size, Object[].class);
        }
    }

    public int size() {
        return size;
    }

    private void checkElement(int index) {
        if (index < 0 || index >= size) {
            throw new IndexOutOfBoundsException("Index " + index + " out of bounds for length " + size);
        }
    }

    public E get(int index) {
        checkElement(index);
        return (E) values[index];
    }

    public E set(int index, E value) {
        checkElement(index);
        E old = (E) values[index];
        values[index] = value;
        return old;
    }

    public void ensureCapacity(int capacity) {
        if (capacity > values.length) {
            values = Arrays.copyOf(values, Math.max(capacity, values.length + (values.length >> 1) + 1));
        }
    }

    public boolean add(E value) {
        add(size, value);
        return true;
    }

    public void add(int index, E value) {
        checkPosition(index);
        ensureCapacity(size + 1);
        System.arraycopy(values, index, values, index + 1, size - index);
        values[index] = value;
        size++;
        modCount++;
    }

    public E remove(int index) {
        checkElement(index);
        E old = (E) values[index];
        System.arraycopy(values, index + 1, values, index, size - index - 1);
        values[--size] = null;
        modCount++;
        return old;
    }

    public boolean remove(Object value) {
        int at = indexOf(value);
        if (at < 0) {
            return false;
        }
        remove(at);
        return true;
    }

    public void clear() {
        for (int i = 0; i < size; i++) {
            values[i] = null;
        }
        size = 0;
        modCount++;
    }

    public Object[] toArray() {
        return Arrays.copyOf(values, size, Object[].class);
    }

    public void sort(Comparator<? super E> order) {
        Arrays.sort((E[]) values, 0, size, order);
        modCount++;
    }

    public Object clone() {
        return new ArrayList<E>(this);
    }
}
