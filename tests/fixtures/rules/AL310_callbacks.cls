abstract class BatchBase {
    public void execute(Database.BatchableContext ctx, List<SObject> scope) {}
    public void finish(Database.BatchableContext ctx) {}
    public Database.QueryLocator start(Database.BatchableContext ctx) { return null; }
    public void stale() {} // expect: AL310
}
class Batch extends BatchBase implements Database.Batchable<SObject>, Schedulable {
    public void execute(SchedulableContext ctx) {}
}
abstract class Base implements System.Queueable {}
class Later extends Base {
    public void execute(System.QueueableContext ctx) {}
    public void oldMethod() {} // expect: AL310
}
