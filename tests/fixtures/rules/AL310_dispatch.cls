interface Task {
    void run();
    void stale(); // expect: AL310
}
class Worker implements Task {
    public void run() {}
    public void stale() {} // expect: AL310
    public void helper() {} // expect: AL310
}
virtual class Parent {
    public virtual void inherited() {}
    public void obsolete() {} // expect: AL310
}
class Child extends Parent {}
class Queueable {}
class Job implements System.Queueable {
    public void execute(System.QueueableContext ctx) {}
    public void other() {} // expect: AL310
}
class Caller {
    void invoke(Task task) {
        task.run();
        new Child().inherited();
    }
}
