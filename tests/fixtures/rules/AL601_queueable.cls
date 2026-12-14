public class AL601_queueable implements Queueable {
    private String name;
    public void execute(QueueableContext c) {
        Database.query('SELECT Id FROM Account WHERE Name = \'' + name + '\'');
    }
}
