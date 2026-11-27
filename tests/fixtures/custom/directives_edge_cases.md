# Directive Edge Cases

## Name edge cases

::leaf
::leaf-name
::leaf_name
::leaf-
::leaf_
::-leaf
::_leaf
::日本語
::a	b
::a!b
::
:::
::::

## Leaf label edge cases

::leaf[]
::leaf[simple label]
::leaf[with *emphasis* and `code`]
::leaf[escaped \[brackets\] and \\]
::leaf[nested [brackets [deep]]]
::leaf[unclosed
::leaf[a
b]

## Leaf attributes edge cases

::leaf{}
::leaf{#id}
::leaf{.cls1.cls2}
::leaf{#id.cls1 key=val k2="v 2" k3='v 3' bool}
::leaf{ #id .c  a = "b" }
::leaf{a="" b=''}
::leaf{#}
::leaf{.}
::leaf{a=}
::leaf{a="unclosed}
::leaf{a="b"c}
::leaf{a=b	c}
::leaf{a="b"	}
::leaf{k=v}   
::leaf[lbl]{#id.c a=b}

## Container nesting by colon count

::::outer
outer text

:::inner
inner text
:::

after inner
::::

:::extra-close
body
:::::

:::short-close-stays-inside
body
::
still inside
:::

## Indented fences

  ::indented-leaf[lbl]{a=b}

  :::indented-container
  body line
    indented body
  :::

   :::indent3
   line1
      code?
   :::

    :::indent4-is-code
    body
    :::

## Container inside blockquote and list

> :::bq-note
> inside bq
> :::

> :::bq-unclosed-by-exit
> inside bq
outside bq

- :::list-note
  inside list
  :::

- :::list-note-lazy
  first
lazy line
  :::

## Code fence interaction

```markdown
:::not-a-directive
body
:::
```

:::has-code
```
:::
```
:::
```

## Extra edge cases

Paragraph before leaf
::leaf-after-para

Paragraph before container
:::container-after-para
body
:::

  :::indented-blank
  a
    
  b
  :::

  ::::outer-indented
  :::inner-in-indented
  text
  :::
  ::::

[^fn]: :::fn-note
    body in footnote
    :::

:::has-list
- item 1
- item 2
:::

:::empty-body
:::

:::blank-only

:::

:::note[Title *here*]{#id .cls a="1"}
content
:::

> :::bq-blank
> line 1
>
> line 2
> :::

> :::bq-only-fence
lazy after fence

::leaf{#id	.cls}

:::tab-close
body
	:::
:::

	:::tab-open
	body
	:::

## Unclosed container at EOF

:::unclosed-eof
line 1

line 2


