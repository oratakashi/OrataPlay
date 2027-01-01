package java.lang.invoke;

/** Nama dan tipe field mengikuti core-oj (ADR 0007). Access mode dijalankan interpreter. */
public class VarHandle {
    private final Class<?> varType;
    private final Class<?> coordinateType0;
    private final Class<?> coordinateType1;

    VarHandle(Class<?> varType, Class<?> coordinateType0, Class<?> coordinateType1) {
        this.varType = varType;
        this.coordinateType0 = coordinateType0;
        this.coordinateType1 = coordinateType1;
    }
}
