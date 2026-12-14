public class AL501 {
    List<Account> m(List<Account> accs) {
        for (Account a : accs) {
            insert a; // expect: AL501
            List<Contact> c = [SELECT Id FROM Contact WHERE AccountId = :a.Id]; // expect: AL501
            Database.update(a); // expect: AL501
            Messaging.sendEmail(msgs); // expect: AL501
            System.enqueueJob(new Job()); // expect: AL501
            EventBus.publish(evt); // expect: AL501
            Database.rollback(sp); // expect: AL501
            Approval.process(req); // expect: AL501
            System.runAs(u) { } // expect: AL501
            Messaging.renderStoredEmailTemplate(t, w, r); // expect: AL501
        }
        for (Integer i = 0; i < 3; i++) {
            if (i == 2) {
                return [SELECT Id FROM Account];
            }
        }
        for (Account a : [SELECT Id FROM Account LIMIT 10]) { a.Name = 'x'; }
        while (more) { delete toDelete; } // expect: AL501
        do { Database.query(q); } while (more); // expect: AL501
        update accs;
        Database.insert(accs);
        return null;
    }
}
