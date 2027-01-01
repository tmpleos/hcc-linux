mov r8, [rsp + 8]
mov r9, [rsp + 16]
mov rcx, [rsp + 24]
xor eax, eax
test rcx, rcx
jle .Lnt_cmp_done
cmp rcx, 16
jl .Lnt_cmp_byte
.Lnt_cmp_loop:
movdqu xmm0, [r8]
movdqu xmm1, [r9]
pcmpeqb xmm0, xmm1
pmovmskb eax, xmm0
xor eax, 65535
jnz .Lnt_cmp_diff
add r8, 16
add r9, 16
sub rcx, 16
cmp rcx, 16
jge .Lnt_cmp_loop
test rcx, rcx
jz .Lnt_cmp_done
.Lnt_cmp_byte:
movzx edx, byte ptr [r8]
cmp dl, byte ptr [r9]
jne .Lnt_cmp_sign
inc r8
inc r9
dec rcx
jnz .Lnt_cmp_byte
.Lnt_cmp_done:
ret 24
.Lnt_cmp_diff:
bsf eax, eax
movzx edx, byte ptr [r8 + rax]
cmp dl, byte ptr [r9 + rax]
.Lnt_cmp_sign:
mov rax, 1
ja .Lnt_cmp_done
neg rax
ret 24
