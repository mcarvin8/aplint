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
abstract class Processor {
    public abstract void process();
    protected void prepare() {}
    public void obsolete() {} // expect: AL310
}
class Active extends Processor {
    public override void process() { super.prepare(); }
    public void recurse() { recurse(); } // expect: AL310
}
class Sibling extends Processor {
    public override void process() {} // expect: AL310
    public void entry() {}
}
interface RecordTypeInfo {
    Boolean isMaster(); // expect: AL310
    Boolean available();
}
class Caller {
    void invoke(Task task, RecordTypeInfo localInfo, Schema.RecordTypeInfo platformInfo) {
        new Active().process();
        new Sibling().entry();
        localInfo.available();
        platformInfo.isMaster();
        task.run();
        new Child().inherited();
    }
}
class Gateway {
    public void deliver() {}
    public void stale() {} // expect: AL310
}
virtual class Handler {
    protected Gateway gateway;
    protected void process(Set<String> fields) {}
    protected void process(Set<Id> keys) {} // expect: AL310
}
class SpecializedHandler extends Handler {
    public void process(String field) { process(new Set<String>{field}); }
    public void process(Id key) {} // expect: AL310
    public void dispatch() { gateway.deliver(); }
}
class Driver {
    void start(SpecializedHandler handler) {
        handler.process('key');
        handler.dispatch();
    }
}
