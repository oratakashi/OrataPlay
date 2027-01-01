package java.util;

public class ArrayDeque<E> extends AbstractCollection<E> implements Deque<E> {
    private Object[] values;
    private int head;
    private int size;
    private int modCount;

    public ArrayDeque() {
        values = new Object[16];
    }

    public ArrayDeque(int capacity) {
        values = new Object[Math.max(capacity, 16)];
    }

    private int slot(int offset) {
        return Math.floorMod(head + offset, values.length);
    }

    private void reserve() {
        if (size == values.length) {
            Object[] larger = new Object[values.length * 2];
            for (int i = 0; i < size; i++) {
                larger[i] = values[slot(i)];
            }
            values = larger;
            head = 0;
        }
    }

    public int size() {
        return size;
    }

    public void addFirst(E value) {
        Objects.requireNonNull(value);
        reserve();
        head = slot(-1);
        values[head] = value;
        size++;
        modCount++;
    }

    public void addLast(E value) {
        Objects.requireNonNull(value);
        reserve();
        values[slot(size)] = value;
        size++;
        modCount++;
    }

    public boolean add(E value) {
        addLast(value);
        return true;
    }

    public boolean offer(E value) {
        return add(value);
    }

    public void push(E value) {
        addFirst(value);
    }

    public E peekFirst() {
        return size == 0 ? null : (E) values[head];
    }

    public E peekLast() {
        return size == 0 ? null : (E) values[slot(size - 1)];
    }

    public E peek() {
        return peekFirst();
    }

    public E pollFirst() {
        E value = peekFirst();
        if (value != null) {
            values[head] = null;
            head = slot(1);
            size--;
            modCount++;
        }
        return value;
    }

    public E pollLast() {
        E value = peekLast();
        if (value != null) {
            values[slot(size - 1)] = null;
            size--;
            modCount++;
        }
        return value;
    }

    public E poll() {
        return pollFirst();
    }

    private E required(E value) {
        if (value == null) {
            throw new NoSuchElementException();
        }
        return value;
    }

    public E removeFirst() {
        return required(pollFirst());
    }

    public E removeLast() {
        return required(pollLast());
    }

    public E remove() {
        return removeFirst();
    }

    public E pop() {
        return removeFirst();
    }

    public E element() {
        return required(peekFirst());
    }

    public Iterator<E> iterator() {
        return new Iterator<E>() {
            private int next;
            private final int expected = modCount;

            public boolean hasNext() {
                return next < size;
            }

            public E next() {
                if (modCount != expected) {
                    throw new ConcurrentModificationException();
                }
                if (next >= size) {
                    throw new NoSuchElementException();
                }
                return (E) values[slot(next++)];
            }
        };
    }
}
