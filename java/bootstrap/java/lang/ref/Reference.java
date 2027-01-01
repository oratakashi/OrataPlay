package java.lang.ref;

/** Nama field mengikuti yang dipakai VM (ADR 0001). */
public abstract class Reference<T> {
    volatile T referent;
    final ReferenceQueue<? super T> queue;
    Reference<?> queueNext;
    /** Diisi GC: daftar melingkar reference yang baru dikosongkan. */
    Reference<?> pendingNext;

    Reference(T referent, ReferenceQueue<? super T> queue) {
        this.referent = referent;
        this.queue = queue;
    }

    public T get() {
        return referent;
    }

    public void clear() {
        referent = null;
    }
}
