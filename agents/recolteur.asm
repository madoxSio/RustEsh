; recolteur : ramasse la ressource sous lui, mange quand il a faim,
; sinon va vers une case voisine qui a de la ressource, sinon erre au hasard.
; Une seule action (ACT) par tour : chaque branche fait son ACT puis HALT.

    SENSE 2          ; mon énergie
    PUSHI16 30
    LT               ; énergie < 30 ?
    JZ recolter      ; non : on va récolter
    SENSE 3          ; oui : ai-je quelque chose à manger ?
    JZ recolter
    PUSHI16 1
    ACT 3            ; EAT 1 (+10 d'énergie)
    HALT

recolter:
    JUMPDEST
    SENSE 4          ; ressource sur ma case ?
    JZ chercher
    PUSHI16 0
    ACT 1            ; TAKE
    HALT

chercher:
    JUMPDEST
    SENSE 9          ; masque des voisins qui ont de la ressource (bit 0 nord, 1 est, 2 sud, 3 ouest)
    DUP
    JZ errer         ; aucun voisin intéressant
    DUP
    PUSHI16 1
    AND
    JNZ nord
    DUP
    PUSHI16 2
    AND
    JNZ est
    PUSHI16 4
    AND
    JNZ sud
    PUSHI16 3        ; il ne reste que l'ouest
    ACT 0
    HALT

nord:
    JUMPDEST
    DROP
    PUSHI16 0
    ACT 0
    HALT

est:
    JUMPDEST
    DROP
    PUSHI16 1
    ACT 0
    HALT

sud:
    JUMPDEST
    PUSHI16 2
    ACT 0
    HALT

errer:
    JUMPDEST
    DROP
    RAND             ; une direction au hasard (0 à 3)
    PUSHI16 3
    AND
    ACT 0            ; MOVE (peut échouer contre un bord : ce n'est pas grave)
    HALT
