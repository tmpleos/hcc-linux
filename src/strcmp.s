.Lnt_str_compare:
    xor eax, eax
    test rcx, rcx
    jle .Lnt_str_done
    xorps xmm2, xmm2
.Lnt_str_loop:
    cmp rcx, 16
    jl .Lnt_str_byte
    mov eax, r8d
    and eax, 4095
    cmp eax, 4080
    ja .Lnt_str_byte
    mov eax, r9d
    and eax, 4095
    cmp eax, 4080
    ja .Lnt_str_byte
    movdqu xmm0, [r8]
    movdqu xmm1, [r9]
    pcmpeqb xmm0, xmm1
    pcmpeqb xmm1, xmm2
    pmovmskb eax, xmm0
    pmovmskb edx, xmm1
    xor eax, 65535
    or eax, edx
    jnz .Lnt_str_stop
    add r8, 16
    add r9, 16
    sub rcx, 16
    jnz .Lnt_str_loop
.Lnt_str_done:
    ret
.Lnt_str_stop:
    bsf eax, eax
    add r8, rax
    add r9, rax
.Lnt_str_byte:
    movzx eax, byte ptr [r8]
    movzx edx, byte ptr [r9]
    sub rax, rdx
    jne .Lnt_str_done
    test edx, edx
    jz .Lnt_str_done
    inc r8
    inc r9
    dec rcx
    jnz .Lnt_str_loop
    ret
