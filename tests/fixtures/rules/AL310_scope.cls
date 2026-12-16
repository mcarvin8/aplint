class Worker {
    public void fromField() {}
    public void fromParameter() {} // expect: AL310
    public void fromBlock() {} // expect: AL310
}
class Other {
    public void fromParameter() {}
    public void fromBlock() {}
    public void fromField() {} // expect: AL310
}
class Consumer {
    void first(Other task) { task.fromParameter(); }
    void second() {
        if (enabled) {
            Other task = new Other();
            task.fromBlock();
        }
        task.fromField();
    }
    Worker task;
}
