trigger N2 on Account (before insert) {
    Integer x = 1;
    for (Account a : Trigger.new) { a.Name = 'x'; }
    void helper() { foo(); }
}
