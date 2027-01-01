package java.lang.ref;

/** Antrean sederhana, cukup sampai `core-oj` menggantikannya. */
public class ReferenceQueue<T> {
    private Reference<? extends T> head;

    public synchronized Reference<? extends T> poll() {
        Reference<? extends T> result = head;
        if (result != null) {
            Reference<?> next = result.queueNext;
            if (next == result) {
                head = null;
            } else {
                head = cast(next);
            }
            result.queueNext = null;
        }
        return result;
    }

    /** Dipanggil runtime dengan daftar melingkar dari GC. */
    static void add(Reference<?> list) {
        Reference<?> current = list;
        do {
            Reference<?> next = current.pendingNext;
            current.pendingNext = null;
            if (current.queue != null) {
                current.queue.enqueue(current);
            }
            current = next;
        } while (current != list);
    }

    private synchronized void enqueue(Reference<?> reference) {
        // Ekor antrean menunjuk dirinya sendiri.
        if (head == null) {
            reference.queueNext = reference;
        } else {
            reference.queueNext = head;
        }
        head = cast(reference);
    }

    private Reference<? extends T> cast(Reference<?> reference) {
        return (Reference<? extends T>) reference;
    }
}
