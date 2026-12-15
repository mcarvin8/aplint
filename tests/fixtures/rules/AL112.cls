// PMD: [apex] Queueable Without Finalizer - positive test case #5302 (1)
public class UserUpdater implements Queueable {
    public List<User> usersToUpdate;
    public UserUpdater(List<User> usersToUpdate) {
        this.usersToUpdate = usersToUpdate;
    }
    public void execute(QueueableContext context) {  // expect: AL112
        update usersToUpdate;
    }
}
// PMD: [apex] Queueable Without Finalizer - negative test case #5302 (0)
public class UserUpdater implements Queueable, Finalizer {
    public List<User> usersToUpdate;
    public UserUpdater(List<User> usersToUpdate) {
        this.usersToUpdate = usersToUpdate;
    }
    public void execute(QueueableContext context) {
        System.attachFinalizer(this);
        update usersToUpdate;
    }
    public void execute(FinalizerContext ctx) {
        if (ctx.getResult() == ParentJobResult.SUCCESS) {
            // Handle success
        } else {
            // Handle failure
        }
    }
}
// Extra case, checked against PMD 7.30.0.
public class B7 implements Database.AllowsCallouts, Queueable {
    public void execute(QueueableContext ctx) {  // expect: AL112
        foo();
    }
    public void execute(SchedulableContext ctx) { }
    public class Inner implements System.Queueable {
        public void execute(QueueableContext ctx) { }
    }
}
// Extra case, checked against PMD 7.30.0.
public class B8 implements queueable {
    public void EXECUTE(System.QueueableContext ctx) { }
    public void execute(queueablecontext ctx) { if (x) { system.ATTACHFINALIZER(f); } }
    public void execute(QueueableContext ctx, Integer y) { }
}
// Extra case, checked against PMD 7.30.0.
public class B9 implements Queueable {
    public void execute(QueueableContext ctx) {  // expect: AL112
        attachFinalizer(f);
        Other.attachFinalizer(f);
    }
}
