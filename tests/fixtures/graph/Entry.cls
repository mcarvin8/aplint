public class Entry {
    @AuraEnabled public static void helper(List<Account> rows) {
        for(Account row : rows) {
            Worker.save(row);
        }
    }
    @AuraEnabled public static void bulkUpdate(List<Account> rows) {
        for(Account row : rows) { row.Name = 'Updated'; }
        update rows;
    }
    @AuraEnabled public static void both() {
        Worker.lookup();
        Worker.lookup();
    }
    @AuraEnabled public static void either(Boolean flag) {
        if(flag) { Worker.lookup(); }
        else { Worker.lookup(); }
    }
    @AuraEnabled public static void viaInstance(List<Account> rows) {
        withWorker(rows, new Worker());
    }
    private static void withWorker(List<Account> rows, Worker helper) {
        for(Account row : rows) { helper.persist(row); }
    }
    @AuraEnabled public static void direct(List<Account> rows) {
        for(Account row : rows) { update row; }
    }
}
