# RunIt-NG — Guida utente

RunIt-NG è un piccolo lanciatore per Windows 10/11. Fai clic destro sul bordo dello schermo e compare
un menu con *i tuoi* programmi, documenti e cartelle: niente barra delle applicazioni da riempire, niente
icone sul desktop. È la riscrittura moderna del classico **RUNit 2.2b1**: un solo file (circa 0,5 MB), senza installazione.

> **Crediti.** RunIt-NG è una versione rielaborata dell'originale **RUNit** di **Andreas Höller** ("lex"),
> <http://www.magister-lex.at/RUNit>. L'idea, il concetto e il programma originale sono opera sua e a lui va il
> giusto credito; RunIt-NG è una reimplementazione indipendente e non ufficiale (rinominata per non confonderla con l'originale).
> L'originale è freeware.
>
> ![Finestra «About» dell'originale RUNit 2.1 BETA-6a](images/original-about.png)

![Il menu di RunIt-NG](images/menu-it-light.png)

## 1. Primi passi

1. Copia `RunIt-NG.exe` dove preferisci (eventualmente con la cartella `lang` accanto, per le altre lingue).
2. Avvialo. Compare una piccola icona nell'area di notifica (la *tray*); al primo avvio trovi un menu di esempio.
3. **Fai clic destro sull'ultimo pixel del bordo destro o sinistro dello schermo**: si apre il menu.
4. **Fai clic sinistro sull'icona nella tray** per aprire le impostazioni e costruire il tuo menu (capitolo 3).

Per avviare RunIt-NG insieme a Windows, spunta *Avvia RunIt-NG con Windows* nelle impostazioni, oppure usa la
stessa voce nel menu (clic destro) dell'icona nella tray.

## 2. Aprire un menu

| Come | Cosa succede |
|---|---|
| **Clic destro su un bordo dello schermo** | apre il menu assegnato a quel bordo. Ognuno dei quattro bordi è diviso in due metà (per esempio *Destra, metà alta* e *Destra, metà bassa*) e ogni metà può aprire un menu diverso. Funziona su tutti i monitor. |
| **Di nuovo clic destro sul bordo** | chiude il menu. |
| **Modificatore + clic destro sulla barra del titolo di una finestra** | apre il menu assegnato a *Titolo finestra* (il modificatore è Maiusc o Ctrl, a scelta). |
| **Scelta rapida globale** (facoltativa, ad es. `ctrl+alt+r`) | apre un menu scelto, nella posizione del mouse. |
| **Ctrl+Maiusc + clic destro ovunque** | apre il menu della tray: utile se hai nascosto l'icona. |

Da sapere:

- Il "bordo" è l'ultima riga/colonna di pixel dello schermo. Se è difficile da centrare, aumenta *Spessore (px)* nelle impostazioni (3–5 px sono comodi).
- Il clic destro su un bordo assegnato lo usa RunIt-NG e non arriva al programma sotto il puntatore (per esempio una barra delle applicazioni agganciata a quel bordo). Se ti dà fastidio, spunta *Anche i bordi richiedono il modificatore*.
- I clic sulle finestre di programmi **eseguiti come amministratore** non vengono visti, a meno che anche RunIt-NG giri come amministratore (è una restrizione di Windows).

## 3. La finestra delle impostazioni

Si apre con un **clic sinistro sull'icona nella tray** (oppure *Impostazioni…* nel suo menu a clic destro). Ha due schede.
Le modifiche si applicano con **Salva**; **Annulla** (o la chiusura della finestra) le scarta.

### 3.1 Scheda "Menu"

![Impostazioni, scheda Menu](images/setup-menus-it-light.png)

- **Set** — un *set* è un menu completo. Puoi averne più d'uno (per esempio *Lavoro*, *Giochi*) e assegnare ciascuno a un bordo diverso. Usa **Nuovo set** / **Elimina set**; la casella **Nome** rinomina il set corrente.
- **L'albero** elenca le voci del set, nell'ordine del menu. Può contenere tre tipi di voce:
  - *programmi* (anche documenti, cartelle, collegamenti, indirizzi web…),
  - *gruppi* (un sottomenu) e
  - *separatori* (una riga).
- **Aggiungi…** aggiunge una voce (scegli il file); **Nuovo gruppo** e **Aggiungi separatore** fanno quello che dicono.
  Le nuove voci vengono inserite dopo quella selezionata — oppure *dentro* di essa, se è selezionato un gruppo.
- **Su / Giù** spostano la voce; **Nel gruppo** la sposta nel gruppo subito sopra; **Fuori** la porta fuori dal suo gruppo; **Rimuovi** la elimina.
- **Voce selezionata** (a destra) modifica la voce:
  - *Titolo* — il testo mostrato nel menu; *Programma / documento* — cosa avviare (**Sfoglia…** per sceglierlo);
  - *Argomenti* — argomenti da riga di comando; *Cartella di lavoro*;
  - *Finestra* — Normale, Ridotta a icona o Ingrandita;
  - *Icona da* — file facoltativo (exe, dll, ico) e *Indice* dell'icona; se vuoto si usa l'icona del programma. Il riquadro accanto al titolo mostra l'icona che otterrai;
  - *Posiziona la finestra all'avvio* — mette la nuova finestra nella posizione e dimensione indicate.
- **Trascina file da Esplora risorse su questa finestra** per aggiungerli in fretta.

### 3.2 Scheda "Attivazione e opzioni"

![Impostazioni, scheda Attivazione e opzioni](images/setup-options-it-light.png)

- **Quale menu si apre dove** — per ciascuna delle otto metà dei bordi e per la barra del titolo scegli il set da aprire (o *(nessuno)*).
- **Mostra le icone nei menu / Icone grandi** — icone accanto alle voci.
- **Avvia subito la voce se il set ne ha una sola** — salta il menu.
- **Apri il menu nell'angolo dello schermo** — invece che sul puntatore.
- **Nascondi l'icona nella tray** — il menu della tray resta raggiungibile con Ctrl+Maiusc+clic destro.
- **Modificatore** — Maiusc o Ctrl, usato per la barra del titolo. **Anche i bordi richiedono il modificatore** lo impone anche ai bordi.
- **Spessore (px)** — quanti pixel è largo il bordo attivo.
- **Scelta rapida** e **Set della scelta** — per esempio `ctrl+alt+r`; serve almeno un modificatore (`ctrl`, `alt`, `shift`, `win`) più un tasto (una lettera, una cifra, `F1`–`F24`, `space`).
- **Voce impostazioni** — aggiunge ai menu una voce che apre le impostazioni: *Nascosta*, *In alto* o *In basso*.
- **Tema** — come Windows, chiaro o scuro. **Lingua** — come Windows, English o una traduzione installata (entrambi si applicano alla riapertura delle impostazioni; per i menu usa *Ricarica la configurazione* nel menu della tray).
- **Trascina file su un bordo attivo per aggiungerli** e **Avvia RunIt-NG con Windows**.

## 4. Aggiungere file trascinandoli

Mentre trascini un file da Esplora risorse compaiono lungo ogni bordo con un menu assegnato delle strisce sottili e invisibili.
**Rilascia il file sul bordo** dove si trova il menu: viene aggiunto in fondo a quel menu e un breve segnale acustico lo conferma.
(Non è possibile con la finestra delle impostazioni aperta, né da programmi eseguiti come amministratore.)

## 5. Importare la vecchia configurazione di RUNit

Avvia una volta RunIt-NG da un prompt dei comandi (o da un collegamento) con il file `.ini` **principale** del vecchio RUNit:

```
RunIt-NG.exe --import "C:\percorso\runit.ini"
```

Compare un riepilogo (set, voci, assegnazioni dei bordi). Se avvisa che **nessun bordo è assegnato**, hai scelto un file di set aggiuntivo anziché quello principale.
Se RunIt-NG è già in esecuzione, usa poi *Ricarica la configurazione* dal menu della tray. Un file `runit.ini` accanto all'exe viene importato da solo al primo avvio.
Non vengono importati: immagini di sfondo dei menu, caratteri e colori personalizzati, modalità "tutto lo schermo".

## 6. Lingue e temi

Il programma è in inglese; le altre lingue sono piccoli file di testo nella cartella `lang` accanto all'exe (oppure in `%APPDATA%\RunIt-NG\lang`).
È inclusa la traduzione italiana. Per crearne una tua, esegui

```
RunIt-NG.exe --export-lang miaLingua.toml
```

poi modifica i valori (mai le chiavi) nel file, imposta `name` sotto `[meta]` con il nome della tua lingua e salvalo come `lang\<codice>.toml` (ad esempio `de.toml`).
I testi mancanti tornano in inglese. Mantieni i testi lunghi più o meno come quelli inglesi: il layout della finestra è fisso.

## 7. Dove vengono salvate le cose

| Cosa | Dove |
|---|---|
| Impostazioni e menu | `%APPDATA%\RunIt-NG\config.toml` (file di testo semplice; la versione precedente resta come `config.toml.bak`) |
| **Modalità portatile** | metti un `config.toml` accanto a `RunIt-NG.exe`: viene usato al suo posto e non si scrive altro |
| Traduzioni | `lang\*.toml` accanto all'exe, oppure `%APPDATA%\RunIt-NG\lang` |
| Avvio automatico | un valore `RunIt-NG` sotto `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run` |

Puoi modificare `config.toml` con un editor di testo qualsiasi; poi scegli *Ricarica la configurazione* dal menu della tray.
Per disinstallare: esci dal menu della tray, togli la spunta *Avvia RunIt-NG con Windows*, elimina l'exe e la cartella `%APPDATA%\RunIt-NG`.

## 8. Risoluzione dei problemi

- **Non succede nulla quando faccio clic destro sul bordo** — controlla *Quale menu si apre dove*: la metà di bordo che clicchi deve avere un set assegnato. Prova *Spessore (px)* 3–5 e assicurati che il puntatore sia davvero sull'ultima riga/colonna di pixel (con due monitor, il bordo di contatto fra i due è *dentro* gli schermi, non nel punto in cui si toccano).
- **Il menu non si apre su certe finestre** — il programma sotto il puntatore gira come amministratore: avvia anche RunIt-NG come amministratore.
- **"Impossibile registrare la combinazione"** — un altro programma usa già quei tasti: scegline altri.
- **La configurazione sembra rovinata** — copia `config.toml.bak` sopra `config.toml`, oppure elimina `config.toml` per ripartire dal menu di esempio.
- **Una voce non fa nulla** — controlla *Programma / documento* (usa **Sfoglia…**); nomi relativi come `notepad.exe` funzionano per i programmi trovati nel percorso di sistema, ma l'icona della voce può restare vuota.
- **Gira una sola copia** — avviare RunIt-NG due volte ti dice solo che è già in esecuzione.

## 9. Menu della tray

*Impostazioni…* · *Apri config.toml* · *Ricarica la configurazione* · *Avvia con Windows* (con la spunta se attivo) · *Esci da RunIt-NG*.
