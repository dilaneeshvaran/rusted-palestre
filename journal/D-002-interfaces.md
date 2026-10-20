# d-002 - interfaces communes

date : 2026-10-19
auteur : dilan
statut : adoptée
commits concernés : adc1156 (contrats), cbfdae8 (fonctions et mem dans TurnResult)

## contexte

les modules ont besoin des memes types pour etre integres sans reecriture
dilan delegue le choix des interfaces le 19/10 et se charge d'informer le groupe d'ici le 20/10
vincent : loader et fautes, yussef : decodage, alade : environnement, dilan : vm

## options envisagées

- retourner Fault pour toutes les erreurs : simple, mais confond faute vm et panne reseau
- separer les fautes des erreurs de communication : quelques types de plus, respecte l'annexe k

## ce que l'assistant ia a proposé

partager Program, Instruction, Fault, Environment et TurnResult
utiliser EnvironmentError pour distinguer Fault, Io et InvalidResponse
fixer les signatures du loader, du decodeur et de la vm avant leur implementation

## ce que nous avons décidé, et pourquoi

ces contrats sont retenus par delegation de dilan pour permettre le travail des modules

- entree vm : programme, memoire de 256 i64, budget de 1 a 65535, environnement
- sortie : memoire mise a jour, gas_used, fault, act, trace
- callbacks : sense(u8) renvoie un i64, act(ActionKind, i64) un bool, rand() un i64, chacun dans un Result
- Ok(false) signifie un échec d'action normal
- Fault contient les 16 noms de b.5, dont BadHeader réservé au chargement
- Io ou InvalidResponse interrompt l'execution distante sans RESULT
- sur faute, la vm restaure la memoire et l'arene restaure le monde, en gardant gaz, trace et action tentée
- le tampon de trace est reserve avant la boucle d'execution

signatures retenues, implementees depuis cbfdae8 dans src/pbc.rs, src/decode.rs et src/vm.rs :

    Program::load(bytes: &[u8]) -> Result<Program, Fault>
    decode(code: &[u8], pc: usize) -> Result<(Instruction, usize), Fault>

    fn run_turn(
        &mut self,
        program: &Program,
        memory: &mut [i64; 256],
        budget: u16,
        environment: &mut dyn Environment,
    ) -> Result<TurnResult, EnvironmentError>

run_turn est une methode de Machine, TurnResult contient aussi mem depuis cbfdae8
tests/interfaces.rs verifie le contrat, tests/vm_turn.rs couvre son execution et les erreurs
comprehension initiale : signatures et callbacks n'etaient pas encore maitrises, dilan a delegue le choix puis relira le code
transmission aux collegues a faire par dilan

## ce qui nous ferait changer d'avis

un module a besoin d'une donnée manquante ou les tests d'integration montrent une incompatibilite
