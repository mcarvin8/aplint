public with sharing class AL410 {
    static { insert new Log__c(); } // expect: AL410
    public AL410() { insert new Account(Name = 'x'); } // expect: AL410
    public void init() { Database.update(records); } // expect: AL410
    { delete stale; } // expect: AL410
    public void save() { update records; }
    public AL410(Integer x) { this.x = x; }
}
