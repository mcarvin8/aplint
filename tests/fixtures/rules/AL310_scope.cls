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
    private void first(Other task) { task.fromParameter(); } // expect: AL310
    private void second(Boolean enabled) { // expect: AL310
        if (enabled) {
            Other task = new Other();
            task.fromBlock();
        }
        task.fromField();
    }
    private Worker task;
}
