mov rax, [rsp + 8]
mov r8, rax
mov r9, [rsp + 16]
mov rdx, r8
sub rdx, r9
cmp rdx, 16
jb .Lnt_cpy_tail
test r9, 15
jz .Lnt_cpy_block
.Lnt_cpy_align:
mov dl, [r9]
mov [r8], dl
test dl, dl
jz .Lnt_cpy_done
inc r8
inc r9
test r9, 15
jnz .Lnt_cpy_align
.Lnt_cpy_block:
movdqu xmm0, [r9]
xorps xmm1, xmm1
pcmpeqb xmm1, xmm0
pmovmskb edx, xmm1
test edx, edx
jnz .Lnt_cpy_tail
movdqu [r8], xmm0
add r8, 16
add r9, 16
jmp .Lnt_cpy_block
.Lnt_cpy_tail:
mov dl, [r9]
mov [r8], dl
inc r8
inc r9
test dl, dl
jnz .Lnt_cpy_tail
.Lnt_cpy_done:
ret 16
