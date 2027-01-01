package java.lang.invoke;

/** Dibuat VM. `artField` berisi nomor field milik VM. */
final class FieldVarHandle extends VarHandle {
    private final long artField;

    private FieldVarHandle() {
        super(null, null, null);
        artField = 0;
    }
}
