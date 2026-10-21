# d-014 - arithmetique enveloppante et decalages

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : 719445e (execute_binary, NEG, NOT, BNOT et tests/vm_execution.rs), 1d9589f (decalages de 0 bit pour SHR et SAR)

## contexte

D-002 et la carte VIN-02 confient a vincent l'arithmetique, les comparaisons et les operations binaires ; dilan les a ecrites le 20 octobre
la spec impose l'enveloppement sans faute (section 0), la division tronquee vers zero, i64::MIN / -1 = i64::MIN, i64::MIN % -1 = 0 et quatre regles de decalage (B.6)
aucune entree ne documentait ces choix ; celle-ci est ecrite apres le code et consigne son etat, les options sont celles examinees en la redigeant

## options envisagees

- operateurs Rust + - * : lisibles, mais ils paniquent sur debordement quand les debug assertions sont actives, contre l'invariant 5
- methodes checked_* qui changent le debordement en faute : contraire a la spec, un debordement n'est jamais une faute
- methodes wrapping_* : complement a deux exact, y compris wrapping_div et wrapping_rem pour i64::MIN et -1
- wrapping_shl et wrapping_shr pour les decalages : sans panique, mais ils reduisent le compte modulo 64, donc SHL de 1 par 64 rendrait 1 au lieu de 0
- tester le compte dans 0..=63 avant de decaler, et rendre 0 ou le remplissage de signe sinon : un test de plus, mais les quatre regles de B.6 a la lettre

## ce que l'assistant ia a propose

la proposition faite a dilan pendant l'implementation n'a pas ete consignee ; dilan peut la completer ici
pendant la revue de VIN-02, l'assistant de vincent a releve que le compte 0 n'etait teste que pour SHL et a propose les cas SHR et SAR de 1d9589f
il a montre par mutation qu'un decalage traitant 0 comme hors bornes passait l'ancien test et echouait avec le nouveau
en redigeant cette entree, il a signale le piege de wrapping_shl et wrapping_shr, qui masquent le compte au lieu de le borner

## ce que nous avons decide, et pourquoi

ADD, SUB, MUL et NEG utilisent wrapping_add, wrapping_sub, wrapping_mul et wrapping_neg : resultat en complement a deux, sans panique
DIV et MOD testent b == 0 d'abord (DivByZero, gaz deja preleve) puis utilisent wrapping_div et wrapping_rem : troncature vers zero, signe du dividende pour le reste
EQ, LT et GT comparent des i64 signes et rendent 0 ou 1 ; NOT est logique, BNOT est le complement a un
SHL et SHR decalent la valeur lue comme u64 si 0 <= n <= 63, sinon rendent 0 ; SAR decale l'i64 et rend le remplissage de signe hors bornes
tests/vm_execution.rs couvre l'ordre des operandes, le gaz, les comptes -1, 0, 63, 64, i64::MIN et i64::MAX, et la difference entre NOT et BNOT

relecture et comprehension de vincent : a completer par vincent

## ce qui nous ferait changer d'avis

une divergence de resultat ou de gaz avec un autre groupe sur un cas limite, par exemple SAR(-1, 64) ou i64::MIN / -1
une nouvelle version de la spec qui ferait du debordement une faute : il faudrait passer aux methodes checked_*
