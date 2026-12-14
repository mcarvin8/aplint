public with sharing class AL607 {
    static { insert new Log__c(); } // expect: AL607
    public AL607() { insert new Account(Name = 'x'); } // expect: AL607
    public void init() { Database.update(records); } // expect: AL607
    { delete stale; } // expect: AL607
    public void save() { update records; }
}
