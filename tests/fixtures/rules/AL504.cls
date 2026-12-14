public class AL504 {
    void m() {
        List<Account> a = [SELECT Id FROM Account]; // expect: AL504
        List<Account> b = [SELECT Id FROM Account WHERE Name = 'x'];
        List<Account> c = [SELECT Id FROM Account LIMIT 1];
        List<Account> d = [SELECT Id, (SELECT Id FROM Contacts) FROM Account LIMIT 5];
        List<Account> e = Database.query('SELECT Id FROM Account'); // expect: AL504
        List<Account> f = Database.query('SELECT Id FROM Account WHERE Id = :x');
        List<Account> g = Database.query(q);
    }
}
