//! One list for each closed set of names on the wire.

/// Declares a closed enum whose values go on the wire as fixed names.
///
/// One list gives the enum, `ALL`, `as_str`, `parse`, and the enum's serde.
/// So `ALL` holds each value by construction, and each value has one name.
/// The macro also gives a test that each value has its own name, and that
/// the name reads back. Declare at most one such enum in a module, because
/// the test goes in a module of a fixed name.
macro_rules! wire_names {
  (
    $(#[$meta:meta])*
    $vis:vis enum $name:ident {
      $( $(#[$vmeta:meta])* $variant:ident => $wire:literal, )+
    }
  ) => {
    $(#[$meta])*
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    $vis enum $name {
      $( $(#[$vmeta])* $variant, )+
    }

    impl $name {
      /// Every value, in the order of the enum.
      pub const ALL: [$name; <[&str]>::len(&[$($wire),+])] = [$($name::$variant),+];

      /// The name on the wire.
      pub const fn as_str(self) -> &'static str {
        match self {
          $( $name::$variant => $wire, )+
        }
      }

      /// The value that has this name on the wire, if any.
      pub fn parse(name: &str) -> ::std::option::Option<$name> {
        $name::ALL.into_iter().find(|value| value.as_str() == name)
      }
    }

    impl ::serde::Serialize for $name {
      fn serialize<S: ::serde::Serializer>(
        &self,
        serializer: S,
      ) -> ::std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
      }
    }

    impl<'de> ::serde::Deserialize<'de> for $name {
      fn deserialize<D: ::serde::Deserializer<'de>>(
        deserializer: D,
      ) -> ::std::result::Result<Self, D::Error> {
        let name = <::std::string::String as ::serde::Deserialize>::deserialize(deserializer)?;
        $name::parse(&name).ok_or_else(|| {
          <D::Error as ::serde::de::Error>::unknown_variant(&name, &[$($wire),+])
        })
      }
    }

    #[cfg(test)]
    mod wire_name_tests {
      use super::$name;

      #[test]
      fn each_value_has_its_own_name_and_the_name_reads_back() {
        let mut names: Vec<&str> = $name::ALL.into_iter().map($name::as_str).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), $name::ALL.len(), "two values share a name");
        for value in $name::ALL {
          assert_eq!($name::parse(value.as_str()), Some(value));
          let json = ::serde_json::to_string(&value).unwrap();
          assert_eq!(json, format!("\"{}\"", value.as_str()));
          assert_eq!(::serde_json::from_str::<$name>(&json).unwrap(), value);
        }
        assert_eq!($name::parse(""), None);
        assert!(::serde_json::from_str::<$name>("\"\"").is_err());
      }
    }
  };
}

pub(crate) use wire_names;
