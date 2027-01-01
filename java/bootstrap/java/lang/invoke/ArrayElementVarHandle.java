package java.lang.invoke;

final class ArrayElementVarHandle extends VarHandle {
    ArrayElementVarHandle(Class<?> arrayClass) {
        super(arrayClass.getComponentType(), arrayClass, Integer.TYPE);
    }
}
