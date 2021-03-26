use std::{
    alloc::{handle_alloc_error, Layout},
    ptr::NonNull,
};

/// This is mostly copied from bevy_ecs/storage/blob_vec
pub struct BlobVec {
    item_layout: Layout,
    data: NonNull<u8>,
    /// A block used to store temporary values during swap ops
    swap_cache: NonNull<u8>,
    capacity: usize,
    len: usize,
    drop_fn: unsafe fn(*mut u8),
}

pub fn get_drop_fn<T>() -> unsafe fn(*mut u8) {
    return drop_ptr::<T>;

    unsafe fn drop_ptr<T>(x: *mut u8) {
        x.cast::<T>().drop_in_place()
    }
}

impl BlobVec {
    pub fn new<T>() -> Self {
        Self::new_from_layout(Layout::new::<T>(), get_drop_fn::<T>())
    }

    pub fn new_from_layout(layout: Layout, drop_fn: unsafe fn(*mut u8)) -> Self {
        Self::new_from_layout_with_capacity(layout, 0, drop_fn)
    }

    pub fn new_from_layout_with_capacity(
        item_layout: Layout,
        capacity: usize,
        drop_fn: unsafe fn(*mut u8),
    ) -> Self {
        // if layout size is 0, reserve calls will never allocate
        // avoiding alloc errors
        if item_layout.size() == 0 {
            BlobVec {
                swap_cache: NonNull::dangling(),
                data: NonNull::dangling(),
                capacity: usize::MAX, // reason reserve will never allocate
                len: 0,
                item_layout,
                drop_fn,
            }
        } else {
            debug_assert!(item_layout.size() != 0);
            let swap_cache = NonNull::new(unsafe { std::alloc::alloc(item_layout) })
                .unwrap_or_else(|| std::alloc::handle_alloc_error(item_layout));
            let mut vec = Self {
                data: NonNull::dangling(),
                swap_cache,
                item_layout,
                capacity: 0,
                len: 0,
                drop_fn,
            };
            vec.reserve(capacity);
            vec
        }
    }

    // fn get_item(idx: usize) -> *const u8 {}

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn reserve(&mut self, amount: usize) {
        let available_space = self.capacity - self.len;
        if available_space < amount {
            change_capacity(self, self.capacity + (amount - available_space));
        }

        /// make it a nested fn to avoid calling it elsewhere
        fn change_capacity(self_vec: &mut BlobVec, new_capacity: usize) {
            let (array_layout, offset) = self_vec.item_layout.repeat(new_capacity).unwrap();
            debug_assert_eq!(self_vec.item_layout.size(), offset);
            unsafe {
                let data = {
                    if self_vec.capacity == 0 {
                        std::alloc::alloc(array_layout)
                    } else {
                        let (old_array_layout, offset) =
                            self_vec.item_layout.repeat(self_vec.capacity).unwrap();
                        debug_assert_eq!(self_vec.item_layout.size(), offset);
                        // println!()
                        std::alloc::realloc(
                            self_vec.data.as_ptr(),
                            old_array_layout,
                            array_layout.size(),
                        )
                    }
                };
                self_vec.data =
                    NonNull::new(data).unwrap_or_else(|| handle_alloc_error(array_layout));
            }
            self_vec.capacity = new_capacity;
        }
    }

    /// Gets a pointer to the start of the vec
    ///
    /// # Safety
    /// must ensure rust mutability rules are not violated
    #[inline]
    pub unsafe fn get_ptr(&self) -> NonNull<u8> {
        self.data
    }

    /// # Safety
    /// len must be <= capacity. if length is decreased, "out of bounds" items must be dropped.
    /// Newly added items must be immediately populated with valid values and length must be
    /// increased. For better unwind safety, call [BlobVec::set_len] _after_ populating a new
    /// value.
    pub unsafe fn set_len(&mut self, len: usize) {
        debug_assert!(len <= self.capacity());
        self.len = len;
    }

    /// Performs a "swap remove" at the given `index`, which removes the item at `index` and moves
    /// the last item in the [BlobVec] to `index` (if `index` is not the last item). It is the
    /// caller's responsibility to drop the returned pointer, if that is desirable.
    ///
    /// # Safety
    /// It is the caller's responsibility to ensure that `index` is < self.len()
    /// Callers should _only_ access the returned pointer immediately after calling this function.
    #[inline]
    pub unsafe fn swap_remove_and_forget_unchecked(&mut self, index: usize) -> *mut u8 {
        debug_assert!(index < self.len());
        let last = self.len - 1;
        let swap_cache = self.swap_cache.as_ptr();
        std::ptr::copy_nonoverlapping(
            self.get_unchecked(index),
            swap_cache,
            self.item_layout.size(),
        );
        std::ptr::copy(
            self.get_unchecked(last),
            self.get_unchecked(index),
            self.item_layout.size(),
        );
        self.len -= 1;
        swap_cache
    }

    /// Replaces the item at the given `index` with the given value. It is the
    /// caller's responsibility to drop the returned pointer, if that is desirable.
    ///
    /// # Safety
    /// It is the caller's responsibility to ensure that `index` is < self.len()
    /// Callers should _only_ access the returned pointer immediately after calling this function.
    #[inline]
    pub unsafe fn swap_value(&mut self, index: usize, value: *mut u8) -> *mut u8 {
        debug_assert!(index < self.len());
        let swap_cache = self.swap_cache.as_ptr();
        std::ptr::copy_nonoverlapping(
            self.get_unchecked(index),
            swap_cache,
            self.item_layout.size(),
        );
        std::ptr::copy(value, self.get_unchecked(index), self.item_layout.size());
        self.len -= 1;
        swap_cache
    }

    /// # Safety
    /// index must be in-bounds
    #[inline]
    pub unsafe fn swap_remove_and_drop_unchecked(&mut self, index: usize) {
        debug_assert!(index < self.len());
        let value = self.swap_remove_and_forget_unchecked(index);
        (self.drop_fn)(value)
    }

    /// # Safety
    /// `index` must be in bounds
    /// Allows aliased mutable access to `index`'s data. Caller must ensure this does not happen
    #[inline]
    pub unsafe fn set_unchecked(&self, index: usize, value: *mut u8) {
        debug_assert!(index < self.len());
        let ptr = self.get_unchecked(index);
        std::ptr::copy_nonoverlapping(value, ptr, self.item_layout.size());
    }

    /// # Safety
    /// It is the caller's responsibility to ensure that `index` is < self.len()
    #[inline]
    pub unsafe fn get_unchecked(&self, index: usize) -> *mut u8 {
        debug_assert!(index < self.len());
        self.data.as_ptr().add(index * self.item_layout.size())
    }
    /// increases the length by one (and grows the vec if needed) with uninitialized memory and
    /// returns the index
    ///
    /// # Safety
    /// the newly allocated space must be immediately populated with a valid value
    #[inline]
    pub unsafe fn push_uninit(&mut self) -> usize {
        self.reserve(1);
        let index = self.len;
        self.len += 1;
        index
    }

    pub fn clear(&mut self) {
        let len = self.len;
        // We set len to 0 _before_ dropping elements for unwind safety. This ensures we don't
        // accidentally drop elements twice in the event of a drop impl panicking.
        self.len = 0;
        for i in 0..len {
            unsafe {
                // NOTE: this doesn't use self.get_unchecked(i) because the debug_assert on index
                // will panic here due to self.len being set to 0
                let ptr = self.data.as_ptr().add(i * self.item_layout.size());
                (self.drop_fn)(ptr);
            }
        }
    }
}

impl Drop for BlobVec {
    fn drop(&mut self) {
        self.clear();
        if self.item_layout.size() > 0 {
            let (array_layout, _) = self.item_layout.repeat(self.capacity).unwrap();
            unsafe { std::alloc::dealloc(self.data.as_ptr(), array_layout) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{get_drop_fn, BlobVec};
    use core::mem::ManuallyDrop;
    use std::{alloc::Layout, cell::RefCell, ops::DerefMut, rc::Rc};

    #[test]
    fn string_read() {
        unsafe {
            let a = "abcd".to_string();
            // let b = std::ptr::read(&mut a as *mut String);
            let layout = Layout::for_value(&a);
            let b = std::alloc::alloc(layout);
            std::ptr::copy_nonoverlapping((&a as *const String) as *const u8, b, layout.size());
            let b = b.cast::<String>().read();
            assert_eq!(a, b);
            std::mem::forget(b);
        }
    }

    /// # Safety
    ///
    /// `blob_vec` must have a layout that matches Layout::new::<T>()
    unsafe fn push<T>(blob_vec: &mut BlobVec, mut value: ManuallyDrop<T>) {
        let index = blob_vec.push_uninit();
        blob_vec.set_unchecked(index, (value.deref_mut() as *mut T).cast::<u8>());
    }

    /// # Safety
    ///
    /// `blob_vec` must have a layout that matches Layout::new::<T>()
    unsafe fn swap_remove<T>(blob_vec: &mut BlobVec, index: usize) -> T {
        assert!(index < blob_vec.len());
        let value = blob_vec.swap_remove_and_forget_unchecked(index);
        value.cast::<T>().read()
    }

    /// # Safety
    ///
    /// `blob_vec` must have a layout that matches Layout::new::<T>(), it most store a valid T value
    /// at the given `index`
    unsafe fn get_mut<T>(blob_vec: &mut BlobVec, index: usize) -> &mut T {
        assert!(index < blob_vec.len());
        &mut *blob_vec.get_unchecked(index).cast::<T>()
    }

    #[test]
    fn resize_test() {
        let item_layout = Layout::new::<usize>();
        let mut blob_vec =
            BlobVec::new_from_layout_with_capacity(item_layout, 64, get_drop_fn::<usize>());
        unsafe {
            for i in 0..1_000 {
                push(&mut blob_vec, ManuallyDrop::new(i as usize));
            }
        }
        assert_eq!(blob_vec.len(), 1_000);
        assert_eq!(blob_vec.capacity(), 1_000);
    }

    #[derive(Debug, Eq, PartialEq, Clone)]
    struct Foo {
        a: u8,
        b: String,
        drop_counter: Rc<RefCell<usize>>,
    }

    impl Drop for Foo {
        fn drop(&mut self) {
            *self.drop_counter.borrow_mut() += 1;
        }
    }
    #[test]
    fn blob_vec() {
        let drop_counter = Rc::new(RefCell::new(0));
        {
            let item_layout = Layout::new::<Foo>();
            let drop = get_drop_fn::<Foo>();
            let mut blob_vec = BlobVec::new_from_layout_with_capacity(item_layout, 2, drop);
            assert_eq!(blob_vec.capacity(), 2);
            unsafe {
                let foo1 = Foo {
                    a: 42,
                    b: "abc".to_string(),
                    drop_counter: drop_counter.clone(),
                };
                push(&mut blob_vec, ManuallyDrop::new(foo1.clone()));
                assert_eq!(blob_vec.len(), 1);
                assert_eq!(get_mut::<Foo>(&mut blob_vec, 0), &foo1);

                let mut foo2 = Foo {
                    a: 7,
                    b: "xyz".to_string(),
                    drop_counter: drop_counter.clone(),
                };
                push::<Foo>(&mut blob_vec, ManuallyDrop::new(foo2.clone()));
                assert_eq!(blob_vec.len(), 2);
                assert_eq!(blob_vec.capacity(), 2);

                assert_eq!(get_mut::<Foo>(&mut blob_vec, 0), &foo1);
                assert_eq!(get_mut::<Foo>(&mut blob_vec, 1), &foo2);

                get_mut::<Foo>(&mut blob_vec, 1).a += 1;
                assert_eq!(get_mut::<Foo>(&mut blob_vec, 1).a, 8);

                let foo3 = Foo {
                    a: 16,
                    b: "123".to_string(),
                    drop_counter: drop_counter.clone(),
                };

                push(&mut blob_vec, ManuallyDrop::new(foo3.clone()));
                assert_eq!(blob_vec.len(), 3);
                assert_eq!(blob_vec.capacity(), 3);

                let last_index = blob_vec.len() - 1;
                let value = swap_remove::<Foo>(&mut blob_vec, last_index);
                assert_eq!(foo3, value);

                assert_eq!(blob_vec.len(), 2);
                assert_eq!(blob_vec.capacity(), 3);

                println!(" - - - -  marker - - - - -");
                let value = swap_remove::<Foo>(&mut blob_vec, 0);
                assert_eq!(foo1, value);
                assert_eq!(blob_vec.len(), 1);
                assert_eq!(blob_vec.capacity(), 3);

                foo2.a = 8;
                assert_eq!(get_mut::<Foo>(&mut blob_vec, 0), &foo2);
            }
        }

        assert_eq!(*drop_counter.borrow(), 6);
    }

    #[test]
    fn wtf_test() {
        let drop_counter = Rc::new(RefCell::new(0));
        {
            let item_layout = Layout::new::<Foo>();
            let drop = get_drop_fn::<Foo>();
            let mut blob_vec = BlobVec::new_from_layout_with_capacity(item_layout, 2, drop);
            assert_eq!(blob_vec.capacity(), 2);
            unsafe {
                let foo_arr = [
                    Foo {
                        a: 42,
                        b: "abc".to_string(),
                        drop_counter: drop_counter.clone(),
                    },
                    Foo {
                        a: 7,
                        b: "xyz".to_string(),
                        drop_counter: drop_counter.clone(),
                    },
                    Foo {
                        a: 16,
                        b: "123".to_string(),
                        drop_counter: drop_counter.clone(),
                    },
                    Foo {
                        a: 99,
                        b: "woppa".to_string(),
                        drop_counter: drop_counter.clone(),
                    },
                ];
                for (ii, foo) in foo_arr.iter().enumerate() {
                    println!("pushing {}", ii);
                    push(&mut blob_vec, ManuallyDrop::new(foo.clone()));
                    for jj in 0..(ii + 1) {
                        println!("{:?}", foo_arr[jj]);
                        println!("{:?}", get_mut::<Foo>(&mut blob_vec, jj));
                    }
                }
            }
        }
    }
}
