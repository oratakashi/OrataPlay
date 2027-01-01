package java.util;

public interface Deque<E> extends Queue<E> {
    void addFirst(E value);

    void addLast(E value);

    E pollFirst();

    E pollLast();

    E peekFirst();

    E peekLast();

    E removeFirst();

    E removeLast();

    void push(E value);

    E pop();
}
