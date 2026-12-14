public class AL602 { // expect: AL602
    public void m(Account a) { insert a; }
    public class InnerNoDml { void m() { } }
    public class InnerDml { void m(Account a) { Database.update(a); } } // expect: AL602
    public with sharing class InnerShared { void m(Account a) { update a; } }
    public class InnerSoql { List<Account> m() { return [SELECT Id FROM Account]; } } // expect: AL602
    public class InnerSosl { void m() { List<List<SObject>> r = [FIND 'x' IN ALL FIELDS RETURNING Account]; } } // expect: AL602
    public class InnerSavepoint { void m() { Database.setSavepoint(); } } // expect: AL602
    public class InnerQueueable implements Queueable { public void execute(QueueableContext c) { insert new Account(); } }
    public class InnerBatch implements Database.Batchable<SObject> { void m() { insert new Account(); } }
    public class InnerSystemQueueable implements System.Queueable { void m() { insert new Account(); } } // expect: AL602
}
